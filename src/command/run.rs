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
