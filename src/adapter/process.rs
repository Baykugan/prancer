use anyhow::{Context, Result, anyhow, ensure};
use serde::de::DeserializeOwned;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

use super::protocol::{Request, Response};

pub fn invoke<R: DeserializeOwned>(executable: &Path, request: &Request) -> Result<Response<R>> {
    let payload = serde_json::to_vec(request).context("Failed to serialize adapter request")?;

    let mut child = Command::new(executable)
        .arg("--prancer")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("Failed to launch adapter: {}", executable.display()))?;

    let mut stdin = child.stdin.take().context("Failed to open adapter stdin")?;

    let writer = thread::spawn(move || {
        stdin
            .write_all(&payload)
            .context("Failed to write adapter request")
    });

    let output = child
        .wait_with_output()
        .context("Failed to wait for adapter process");

    let write_result = writer
        .join()
        .map_err(|_| anyhow!("Adapter writer thread panicked"))?;

    let output = output?;

    ensure!(
        output.status.success(),
        "Adapter exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    );

    write_result?;

    let response: Response<R> =
        serde_json::from_slice(&output.stdout).context("Invalid adapter response")?;

    ensure!(
        response.version == request.version,
        "Protocol version mismatch: expected {}, received {}",
        request.version,
        response.version
    );

    Ok(response)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::adapter::protocol::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::{Mutex, MutexGuard};
    use tempfile::{TempDir, tempdir};

    static PROCESS_LOCK: Mutex<()> = Mutex::new(());

    fn lock_process() -> MutexGuard<'static, ()> {
        PROCESS_LOCK.lock().unwrap()
    }

    fn mock_adapter(script: &str) -> Result<(MutexGuard<'static, ()>, TempDir, PathBuf)> {
        let guard = lock_process();
        let dir = tempdir()?;
        let path = dir.path().join("adapter");

        fs::write(&path, format!("#!/bin/sh\n{script}\n"))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;

        Ok((guard, dir, path))
    }

    fn run_request() -> Request {
        Request::new(RequestOperation::Run(RunParams {
            target: Target {
                year: 2026,
                day: 3,
                part: 1,
                variant: "default".into(),
            },
            input: PathBuf::from("/path/to/input"),
        }))
    }

    #[test]
    fn invoke_successful_adapter() -> Result<()> {
        let (_guard, _dir, executable) = mock_adapter(
            r#"
            [ "$1" = "--prancer" ] || exit 1

            request=$(cat)

            case "$request" in
                *'"operation":"run"'*) ;;
                *) exit 1 ;;
            esac

            echo 'Adapter diagnostic' >&2
            echo '{"version":1,"status":"success","result":{"answer":42}}'
            "#,
        )?;

        let response: Response<RunResult> = invoke(&executable, &run_request())?;

        assert_eq!(response.version, PROTOCOL_VERSION);

        match response.outcome {
            Outcome::Success {
                result: Some(result),
            } => {
                assert_eq!(result.answer.as_i64(), Some(42));
            }
            other => panic!("Unexpected outcome: {other:?}"),
        }

        Ok(())
    }

    #[test]
    fn invoke_unsupported_operation() -> Result<()> {
        let (_guard, _dir, executable) = mock_adapter(
            r#"
            cat >/dev/null
            echo '{"version":1,"status":"unsupported"}'
            "#,
        )?;

        let request = Request::new(RequestOperation::Capabilities);

        let response: Response<CapabilitiesResult> = invoke(&executable, &request)?;

        assert!(matches!(response.outcome, Outcome::Unsupported { .. }));

        Ok(())
    }

    #[test]
    fn invoke_missing_executable() -> Result<()> {
        let _guard = lock_process();
        let dir = tempdir()?;
        let executable = dir.path().join("missing-adapter");

        let error = invoke::<RunResult>(&executable, &run_request()).unwrap_err();

        assert!(
            error.to_string().contains("Failed to launch adapter"),
            "Unexpected error: {error:#}"
        );

        Ok(())
    }

    #[test]
    fn invoke_nonzero_exit() -> Result<()> {
        let (_guard, _dir, executable) = mock_adapter(
            r#"
            cat >/dev/null
            echo 'Execution failed' >&2
            exit 1
            "#,
        )?;

        let error = invoke::<RunResult>(&executable, &run_request()).unwrap_err();

        assert!(
            error.to_string().contains("Adapter exited"),
            "Unexpected error: {error:#}"
        );

        assert!(
            error.to_string().contains("Execution failed"),
            "Unexpected error: {error:#}"
        );

        Ok(())
    }

    #[test]
    fn invoke_invalid_response() -> Result<()> {
        let (_guard, _dir, executable) = mock_adapter(
            r#"
            cat >/dev/null
            echo 'Not valid JSON'
            "#,
        )?;

        let error = invoke::<RunResult>(&executable, &run_request()).unwrap_err();

        assert!(
            error.to_string().contains("Invalid adapter response"),
            "Unexpected error: {error:#}"
        );

        Ok(())
    }

    #[test]
    fn invoke_protocol_version_mismatch() -> Result<()> {
        let (_guard, _dir, executable) = mock_adapter(
            r#"
            cat >/dev/null
            echo '{"version":2,"status":"success","result":{"answer":42}}'
            "#,
        )?;

        let error = invoke::<RunResult>(&executable, &run_request()).unwrap_err();

        assert!(
            error.to_string().contains("Protocol version mismatch"),
            "Unexpected error: {error:#}"
        );

        Ok(())
    }
}
