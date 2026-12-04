use crate::aoc::client::AocClient;
use crate::aoc::throttle::RequestThrottle;
use crate::cli::SessionCommand;
use crate::session::SessionManager;
use anyhow::{Context, Result};

pub fn execute(
    command: SessionCommand,
    sessions: &SessionManager,
    throttle: RequestThrottle,
) -> Result<()> {
    match command {
        SessionCommand::Set => set(sessions),
        SessionCommand::Status { check } => status(sessions, check, throttle),
        SessionCommand::Remove => remove(sessions),
    }
}

fn set(sessions: &SessionManager) -> Result<()> {
    let token =
        rpassword::prompt_password("Session token: ").context("Failed to read session token")?;

    sessions.save(&token)?;

    println!("Session token saved");

    Ok(())
}

fn status(sessions: &SessionManager, check: bool, throttle: RequestThrottle) -> Result<()> {
    let Some(token) = sessions.load()? else {
        println!("No session token configured");
        return Ok(());
    };

    if !check {
        println!("Session token configured");
        return Ok(());
    }

    let client = AocClient::new(&token, throttle)?;

    if client.validate_session()? {
        println!("Session token is valid");
    } else {
        println!("Session token is invalid");
    }

    Ok(())
}

fn remove(sessions: &SessionManager) -> Result<()> {
    sessions.remove()?;

    println!("Session token removed");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::{TempDir, tempdir};

    const TOKEN: &str = "0123456789abcdef";

    fn setup() -> (TempDir, SessionManager) {
        let dir = tempdir().unwrap();
        let sessions = SessionManager::new(dir.path().join("sessions"));

        (dir, sessions)
    }

    fn throttle(dir: &TempDir) -> RequestThrottle {
        RequestThrottle::new(dir.path().join("last-request"))
    }

    #[test]
    fn status_configured_session() {
        let (dir, sessions) = setup();

        sessions.save(TOKEN).unwrap();

        execute(
            SessionCommand::Status { check: false },
            &sessions,
            throttle(&dir),
        )
        .unwrap();

        assert_eq!(sessions.load().unwrap().as_deref(), Some(TOKEN));
    }

    #[test]
    fn status_missing_session() {
        let (dir, sessions) = setup();

        execute(
            SessionCommand::Status { check: false },
            &sessions,
            throttle(&dir),
        )
        .unwrap();

        assert_eq!(sessions.load().unwrap(), None);
        assert!(!dir.path().join("sessions").exists());
    }

    #[test]
    fn status_invalid_session() {
        let (dir, sessions) = setup();

        let root = dir.path().join("sessions");

        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("default"), "invalid token").unwrap();

        let error = execute(
            SessionCommand::Status { check: false },
            &sessions,
            throttle(&dir),
        )
        .unwrap_err();

        assert_eq!(error.to_string(), "Session token contains whitespace");
    }

    #[test]
    fn status_storage_failure() {
        let (dir, sessions) = setup();

        fs::create_dir_all(dir.path().join("sessions/default")).unwrap();

        let error = execute(
            SessionCommand::Status { check: false },
            &sessions,
            throttle(&dir),
        )
        .unwrap_err();

        assert!(
            error.to_string().contains("Failed to read session token"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn remove_configured_session() {
        let (dir, sessions) = setup();

        sessions.save(TOKEN).unwrap();

        execute(SessionCommand::Remove, &sessions, throttle(&dir)).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
        assert!(!dir.path().join("sessions/default").exists());
    }

    #[test]
    fn remove_missing_session() {
        let (dir, sessions) = setup();

        execute(SessionCommand::Remove, &sessions, throttle(&dir)).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
        assert!(!dir.path().join("sessions").exists());
    }

    #[test]
    fn remove_invalid_session() {
        let (dir, sessions) = setup();

        let root = dir.path().join("sessions");

        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("default"), "invalid token").unwrap();

        execute(SessionCommand::Remove, &sessions, throttle(&dir)).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
    }

    #[test]
    fn remove_storage_failure() {
        let (dir, sessions) = setup();

        fs::create_dir_all(dir.path().join("sessions/default")).unwrap();

        let error = execute(SessionCommand::Remove, &sessions, throttle(&dir)).unwrap_err();

        assert!(
            error.to_string().contains("Failed to remove session token"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn remove_preserves_other_sessions() {
        let (dir, sessions) = setup();

        sessions.save(TOKEN).unwrap();

        let other = dir.path().join("sessions/personal");

        fs::write(&other, "other-token").unwrap();

        execute(SessionCommand::Remove, &sessions, throttle(&dir)).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
        assert_eq!(fs::read_to_string(other).unwrap(), "other-token");
    }

    #[test]
    fn status_after_removal() {
        let (dir, sessions) = setup();

        sessions.save(TOKEN).unwrap();

        execute(
            SessionCommand::Status { check: false },
            &sessions,
            throttle(&dir),
        )
        .unwrap();
        execute(SessionCommand::Remove, &sessions, throttle(&dir)).unwrap();
        execute(
            SessionCommand::Status { check: false },
            &sessions,
            throttle(&dir),
        )
        .unwrap();

        assert_eq!(sessions.load().unwrap(), None);
    }
}
