use anyhow::{Context, Result};

use crate::cli::SessionCommand;
use crate::session::SessionManager;

pub fn execute(command: SessionCommand, sessions: &SessionManager) -> Result<()> {
    match command {
        SessionCommand::Set => set(sessions),
        SessionCommand::Status => status(sessions),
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

fn status(sessions: &SessionManager) -> Result<()> {
    match sessions.load()? {
        Some(_) => println!("Session token configured"),
        None => println!("No session token configured"),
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

    #[test]
    fn status_configured_session() {
        let (_dir, sessions) = setup();

        sessions.save(TOKEN).unwrap();

        execute(SessionCommand::Status, &sessions).unwrap();

        assert_eq!(sessions.load().unwrap().as_deref(), Some(TOKEN));
    }

    #[test]
    fn status_missing_session() {
        let (dir, sessions) = setup();

        execute(SessionCommand::Status, &sessions).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
        assert!(!dir.path().join("sessions").exists());
    }

    #[test]
    fn status_invalid_session() {
        let (dir, sessions) = setup();

        let root = dir.path().join("sessions");

        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("default"), "invalid token").unwrap();

        let error = execute(SessionCommand::Status, &sessions).unwrap_err();

        assert_eq!(error.to_string(), "Session token contains whitespace");
    }

    #[test]
    fn status_storage_failure() {
        let (dir, sessions) = setup();

        fs::create_dir_all(dir.path().join("sessions/default")).unwrap();

        let error = execute(SessionCommand::Status, &sessions).unwrap_err();

        assert!(
            error.to_string().contains("Failed to read session token"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn remove_configured_session() {
        let (dir, sessions) = setup();

        sessions.save(TOKEN).unwrap();

        execute(SessionCommand::Remove, &sessions).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
        assert!(!dir.path().join("sessions/default").exists());
    }

    #[test]
    fn remove_missing_session() {
        let (dir, sessions) = setup();

        execute(SessionCommand::Remove, &sessions).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
        assert!(!dir.path().join("sessions").exists());
    }

    #[test]
    fn remove_invalid_session() {
        let (dir, sessions) = setup();

        let root = dir.path().join("sessions");

        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("default"), "invalid token").unwrap();

        execute(SessionCommand::Remove, &sessions).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
    }

    #[test]
    fn remove_storage_failure() {
        let (dir, sessions) = setup();

        fs::create_dir_all(dir.path().join("sessions/default")).unwrap();

        let error = execute(SessionCommand::Remove, &sessions).unwrap_err();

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

        execute(SessionCommand::Remove, &sessions).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
        assert_eq!(fs::read_to_string(other).unwrap(), "other-token");
    }

    #[test]
    fn status_after_removal() {
        let (_dir, sessions) = setup();

        sessions.save(TOKEN).unwrap();

        execute(SessionCommand::Status, &sessions).unwrap();
        execute(SessionCommand::Remove, &sessions).unwrap();
        execute(SessionCommand::Status, &sessions).unwrap();

        assert_eq!(sessions.load().unwrap(), None);
    }
}
