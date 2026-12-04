use anyhow::{Context, Result, bail, ensure};

use crate::adapter::process::invoke;
use crate::adapter::protocol::{
    Outcome, Request, RequestOperation, Response, RunParams, RunResult, Target,
};
use crate::cli::RunArgs;
use crate::config::Config;

pub fn execute(args: RunArgs, config: &Config) -> Result<()> {
    let language = args
        .language
        .as_deref()
        .or(config.defaults.language.as_deref())
        .context("No language specified or configured")?;

    let executable = config
        .adapter(language)
        .with_context(|| format!("No registered adapter for {language}"))?;

    let input = args
        .input
        .canonicalize()
        .with_context(|| format!("Failed to resolve input path: {}", args.input.display()))?;

    ensure!(input.is_file(), "Input must be a file: {}", input.display());

    let request = Request::new(RequestOperation::Run(RunParams {
        target: Target {
            year: args.year,
            day: args.day,
            part: args.part,
            variant: args.variant,
        },
        input,
    }));

    let response: Response<RunResult> = invoke(executable, &request)?;

    match response.outcome {
        Outcome::Success { result } => {
            let result = result.context("Adapter response is missing run result")?;

            println!("{}", result.answer);

            Ok(())
        }

        Outcome::Unsolved { message } => {
            bail!("{}", message.as_deref().unwrap_or("Solution unavailable"))
        }

        Outcome::Unsupported { message } => {
            bail!(
                "{}",
                message.as_deref().unwrap_or("Run operation unsupported")
            )
        }

        Outcome::Failure { message } => {
            bail!(
                "{}",
                message.as_deref().unwrap_or("Adapter execution failed")
            )
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::test_utils::lock_process;
    use serde_json::json;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    fn setup() -> (TempDir, Config, RunArgs) {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("input.txt");

        fs::write(&input, "example input\n").unwrap();

        let args = RunArgs {
            language: Some("haskell".into()),
            year: 2026,
            day: 1,
            part: 1,
            variant: "default".into(),
            input,
        };

        (dir, Config::default(), args)
    }

    fn register_adapter(dir: &TempDir, config: &mut Config, response: &str) {
        let executable = dir.path().join("adapter");

        let script = format!(
            "#!/bin/sh\n\
             cat >/dev/null\n\
             cat <<'EOF'\n\
             {response}\n\
             EOF\n"
        );

        fs::write(&executable, script).unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();

        config.set_adapter("haskell".into(), executable);
    }

    const SUCCESS_RESPONSE: &str = r#"{
        "version": 1,
        "status": "success",
        "result": {"answer": "42"}
    }"#;

    #[test]
    fn run_successful_answers() {
        let _guard = lock_process();

        for answer in [
            "42",
            "-42",
            "123456789012345678901234567890",
            "CMZ",
            "001234",
        ] {
            let (dir, mut config, args) = setup();

            let response = json!({
                "version": 1,
                "status": "success",
                "result": {"answer": answer}
            });

            register_adapter(&dir, &mut config, &response.to_string());

            execute(args, &config).unwrap();
        }
    }

    #[test]
    fn run_invalid_answer_type() {
        let _guard = lock_process();

        for answer in [json!(42), json!(true), json!(null), json!([]), json!({})] {
            let (dir, mut config, args) = setup();

            let response = json!({
                "version": 1,
                "status": "success",
                "result": {"answer": answer}
            });

            register_adapter(&dir, &mut config, &response.to_string());

            let error = execute(args, &config).unwrap_err();

            assert!(
                error.to_string().contains("Invalid adapter response"),
                "Unexpected error: {error:#}"
            );
        }
    }

    #[test]
    fn run_default_language() {
        let _guard = lock_process();
        let (dir, mut config, mut args) = setup();

        register_adapter(&dir, &mut config, SUCCESS_RESPONSE);

        config.defaults.language = Some("haskell".into());
        args.language = None;

        execute(args, &config).unwrap();
    }

    #[test]
    fn run_explicit_language_overrides_default() {
        let _guard = lock_process();
        let (dir, mut config, args) = setup();

        register_adapter(&dir, &mut config, SUCCESS_RESPONSE);

        config.defaults.language = Some("unknown".into());

        execute(args, &config).unwrap();
    }

    #[test]
    fn run_without_language() {
        let (_dir, config, mut args) = setup();

        args.language = None;

        let error = execute(args, &config).unwrap_err();

        assert_eq!(error.to_string(), "No language specified or configured");
    }

    #[test]
    fn run_unregistered_adapter() {
        let (_dir, config, args) = setup();

        let error = execute(args, &config).unwrap_err();

        assert_eq!(error.to_string(), "No registered adapter for haskell");
    }

    #[test]
    fn run_missing_input() {
        let (dir, mut config, mut args) = setup();

        config.set_adapter("haskell".into(), dir.path().join("adapter"));

        args.input = dir.path().join("missing.txt");

        let error = execute(args, &config).unwrap_err();

        assert!(
            error.to_string().contains("Failed to resolve input path"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn run_directory_as_input() {
        let (dir, mut config, mut args) = setup();

        config.set_adapter("haskell".into(), dir.path().join("adapter"));

        args.input = dir.path().to_path_buf();

        let error = execute(args, &config).unwrap_err();

        assert!(
            error.to_string().contains("Input must be a file"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn run_missing_result() {
        let _guard = lock_process();
        let (dir, mut config, args) = setup();

        register_adapter(&dir, &mut config, r#"{"version": 1, "status": "success"}"#);

        let error = execute(args, &config).unwrap_err();

        assert_eq!(error.to_string(), "Adapter response is missing run result");
    }

    #[test]
    fn run_unsuccessful_responses() {
        let _guard = lock_process();

        for (status, expected) in [
            ("unsolved", "Solution unavailable"),
            ("unsupported", "Run operation unsupported"),
            ("failure", "Adapter execution failed"),
        ] {
            let (dir, mut config, args) = setup();

            let response = json!({
                "version": 1,
                "status": status
            });

            register_adapter(&dir, &mut config, &response.to_string());

            let error = execute(args, &config).unwrap_err();

            assert_eq!(error.to_string(), expected);
        }
    }

    #[test]
    fn run_adapter_error_messages() {
        let _guard = lock_process();

        for status in ["unsolved", "unsupported", "failure"] {
            let (dir, mut config, args) = setup();

            let response = json!({
                "version": 1,
                "status": status,
                "message": "Custom adapter message"
            });

            register_adapter(&dir, &mut config, &response.to_string());

            let error = execute(args, &config).unwrap_err();

            assert_eq!(error.to_string(), "Custom adapter message");
        }
    }

    #[test]
    fn run_missing_executable() {
        let _guard = lock_process();
        let (dir, mut config, args) = setup();

        config.set_adapter("haskell".into(), dir.path().join("missing"));

        let error = execute(args, &config).unwrap_err();

        assert!(
            error.to_string().contains("Failed to launch adapter"),
            "Unexpected error: {error:#}"
        );
    }
}
