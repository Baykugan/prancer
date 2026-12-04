use anyhow::{Context, Result, ensure};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub struct SessionManager {
    root: PathBuf,
}

impl SessionManager {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn session_path(&self) -> PathBuf {
        self.root.join("default")
    }

    pub fn load(&self) -> Result<Option<String>> {
        let path = self.session_path();

        match fs::read_to_string(&path) {
            Ok(content) => {
                let token = validate_token(&content)?;

                Ok(Some(token.to_owned()))
            }

            Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),

            Err(err) => Err(err).context("Failed to read session token"),
        }
    }

    pub fn save(&self, token: &str) -> Result<()> {
        let token = validate_token(token)?;

        fs::create_dir_all(&self.root).context("Failed to create sessions directory")?;

        let path = self.session_path();

        let mut options = OpenOptions::new();

        options.write(true).create(true);

        #[cfg(unix)]
        options.mode(0o600);

        let mut file = options.open(&path).context("Failed to open session file")?;

        #[cfg(unix)]
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .context("Failed to secure session file permissions")?;

        file.set_len(0).context("Failed to truncate session file")?;

        file.write_all(token.as_bytes())
            .context("Failed to write session token")?;

        Ok(())
    }

    pub fn remove(&self) -> Result<()> {
        let path = self.session_path();

        match fs::remove_file(&path) {
            Ok(()) => Ok(()),

            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),

            Err(err) => Err(err).context("Failed to remove session token"),
        }
    }
}

fn validate_token(token: &str) -> Result<&str> {
    let token = token.trim();

    ensure!(!token.is_empty(), "Session token is empty");

    ensure!(
        !token.chars().any(char::is_whitespace),
        "Session token contains whitespace"
    );

    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{TempDir, tempdir};

    const TOKEN: &str = "0123456789abcdef";
    const OTHER_TOKEN: &str = "fedcba9876543210";

    fn setup() -> (TempDir, SessionManager) {
        let dir = tempdir().unwrap();
        let manager = SessionManager::new(dir.path().join("sessions"));

        (dir, manager)
    }

    fn write_token(manager: &SessionManager, content: &str) {
        fs::create_dir_all(&manager.root).unwrap();
        fs::write(manager.session_path(), content).unwrap();
    }

    #[test]
    fn session_path() {
        let (dir, manager) = setup();

        assert_eq!(manager.session_path(), dir.path().join("sessions/default"));
    }

    #[test]
    fn new_does_not_create_directories() {
        let (_dir, manager) = setup();

        assert!(!manager.root.exists());
    }

    #[test]
    fn load_missing_session_directory() {
        let (_dir, manager) = setup();

        assert_eq!(manager.load().unwrap(), None);
        assert!(!manager.root.exists());
    }

    #[test]
    fn load_missing_session_file() {
        let (_dir, manager) = setup();

        fs::create_dir_all(&manager.root).unwrap();

        assert_eq!(manager.load().unwrap(), None);
    }

    #[test]
    fn load_valid_token() {
        let (_dir, manager) = setup();

        write_token(&manager, TOKEN);

        assert_eq!(manager.load().unwrap().as_deref(), Some(TOKEN));
    }

    #[test]
    fn load_trims_surrounding_whitespace() {
        let (_dir, manager) = setup();

        for content in [
            format!("{TOKEN}\n"),
            format!("{TOKEN}\r\n"),
            format!("  {TOKEN}  "),
            format!("\t{TOKEN}\n"),
        ] {
            write_token(&manager, &content);

            assert_eq!(manager.load().unwrap().as_deref(), Some(TOKEN));
        }
    }

    #[test]
    fn load_empty_token() {
        let (_dir, manager) = setup();

        write_token(&manager, "");

        let error = manager.load().unwrap_err();

        assert_eq!(error.to_string(), "Session token is empty");
    }

    #[test]
    fn load_whitespace_only_token() {
        let (_dir, manager) = setup();

        for content in [" ", "\n", "\t", " \t\r\n "] {
            write_token(&manager, content);

            let error = manager.load().unwrap_err();

            assert_eq!(error.to_string(), "Session token is empty");
        }
    }

    #[test]
    fn load_token_with_internal_whitespace() {
        let (_dir, manager) = setup();

        for content in ["abc def", "abc\ndef", "abc\tdef", "abc\rdef"] {
            write_token(&manager, content);

            let error = manager.load().unwrap_err();

            assert_eq!(error.to_string(), "Session token contains whitespace");
        }
    }

    #[test]
    fn load_invalid_utf8() {
        let (_dir, manager) = setup();

        fs::create_dir_all(&manager.root).unwrap();
        fs::write(manager.session_path(), [0xff, 0xfe]).unwrap();

        let error = manager.load().unwrap_err();

        assert!(
            error.to_string().contains("Failed to read session token"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn load_directory_as_session_file() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.session_path()).unwrap();

        let error = manager.load().unwrap_err();

        assert!(
            error.to_string().contains("Failed to read session token"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn save_valid_token() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();

        assert!(manager.session_path().is_file());

        assert_eq!(fs::read_to_string(manager.session_path()).unwrap(), TOKEN);
    }

    #[test]
    fn save_and_load_token() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();

        assert_eq!(manager.load().unwrap().as_deref(), Some(TOKEN));
    }

    #[test]
    fn save_creates_session_directory() {
        let (_dir, manager) = setup();

        assert!(!manager.root.exists());

        manager.save(TOKEN).unwrap();

        assert!(manager.root.is_dir());
        assert!(manager.session_path().is_file());
    }

    #[test]
    fn save_trims_surrounding_whitespace() {
        let (_dir, manager) = setup();

        manager.save(&format!(" \t{TOKEN}\r\n")).unwrap();

        assert_eq!(fs::read_to_string(manager.session_path()).unwrap(), TOKEN);
    }

    #[test]
    fn save_replaces_existing_token() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();
        manager.save(OTHER_TOKEN).unwrap();

        assert_eq!(manager.load().unwrap().as_deref(), Some(OTHER_TOKEN));
    }

    #[test]
    fn save_shorter_token_truncates_existing_file() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();
        manager.save("abc").unwrap();

        assert_eq!(fs::read_to_string(manager.session_path()).unwrap(), "abc");
    }

    #[test]
    fn save_same_token_twice() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();
        manager.save(TOKEN).unwrap();

        assert_eq!(fs::read_to_string(manager.session_path()).unwrap(), TOKEN);
    }

    #[test]
    fn save_empty_token() {
        let (_dir, manager) = setup();

        let error = manager.save("").unwrap_err();

        assert_eq!(error.to_string(), "Session token is empty");
        assert!(!manager.root.exists());
    }

    #[test]
    fn save_whitespace_only_token() {
        let (_dir, manager) = setup();

        for token in [" ", "\n", "\t", " \t\r\n "] {
            let error = manager.save(token).unwrap_err();

            assert_eq!(error.to_string(), "Session token is empty");
        }

        assert!(!manager.root.exists());
    }

    #[test]
    fn save_token_with_internal_whitespace() {
        let (_dir, manager) = setup();

        for token in ["abc def", "abc\ndef", "abc\tdef", "abc\rdef"] {
            let error = manager.save(token).unwrap_err();

            assert_eq!(error.to_string(), "Session token contains whitespace");
        }

        assert!(!manager.root.exists());
    }

    #[test]
    fn invalid_replacement_preserves_existing_token() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();

        for token in ["", " \n", "invalid token", "abc\ndef"] {
            assert!(manager.save(token).is_err());

            assert_eq!(fs::read_to_string(manager.session_path()).unwrap(), TOKEN);
        }
    }

    #[test]
    fn save_invalid_session_directory() {
        let (_dir, manager) = setup();

        fs::write(&manager.root, "not a directory").unwrap();

        let error = manager.save(TOKEN).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("Failed to create sessions directory"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn save_directory_as_session_file() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.session_path()).unwrap();

        let error = manager.save(TOKEN).unwrap_err();

        assert!(
            error.to_string().contains("Failed to open session file"),
            "Unexpected error: {error:#}"
        );
    }

    #[test]
    fn remove_existing_token() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();

        assert!(manager.session_path().is_file());

        manager.remove().unwrap();

        assert!(!manager.session_path().exists());
        assert_eq!(manager.load().unwrap(), None);
    }

    #[test]
    fn remove_missing_session_directory() {
        let (_dir, manager) = setup();

        manager.remove().unwrap();

        assert!(!manager.root.exists());
    }

    #[test]
    fn remove_missing_session_file() {
        let (_dir, manager) = setup();

        fs::create_dir_all(&manager.root).unwrap();

        manager.remove().unwrap();

        assert!(manager.root.is_dir());
        assert!(!manager.session_path().exists());
    }

    #[test]
    fn remove_is_idempotent() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();

        manager.remove().unwrap();
        manager.remove().unwrap();

        assert_eq!(manager.load().unwrap(), None);
    }

    #[test]
    fn remove_directory_as_session_file() {
        let (_dir, manager) = setup();

        fs::create_dir_all(manager.session_path()).unwrap();

        let error = manager.remove().unwrap_err();

        assert!(
            error.to_string().contains("Failed to remove session token"),
            "Unexpected error: {error:#}"
        );

        assert!(manager.session_path().is_dir());
    }

    #[test]
    fn remove_preserves_sessions_directory() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();
        manager.remove().unwrap();

        assert!(manager.root.is_dir());
    }

    #[test]
    fn remove_preserves_other_sessions() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();

        let other = manager.root.join("personal");

        fs::write(&other, OTHER_TOKEN).unwrap();

        manager.remove().unwrap();

        assert!(!manager.session_path().exists());
        assert_eq!(fs::read_to_string(other).unwrap(), OTHER_TOKEN);
    }

    #[test]
    fn save_preserves_other_sessions() {
        let (_dir, manager) = setup();

        fs::create_dir_all(&manager.root).unwrap();

        let other = manager.root.join("personal");

        fs::write(&other, OTHER_TOKEN).unwrap();

        manager.save(TOKEN).unwrap();

        assert_eq!(manager.load().unwrap().as_deref(), Some(TOKEN));

        assert_eq!(fs::read_to_string(other).unwrap(), OTHER_TOKEN);
    }

    #[test]
    fn save_after_removal() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();
        manager.remove().unwrap();
        manager.save(OTHER_TOKEN).unwrap();

        assert_eq!(manager.load().unwrap().as_deref(), Some(OTHER_TOKEN));
    }

    #[cfg(unix)]
    #[test]
    fn save_creates_secure_file_permissions() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();

        let permissions = fs::metadata(manager.session_path()).unwrap().permissions();

        assert_eq!(permissions.mode() & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn save_corrects_existing_file_permissions() {
        let (_dir, manager) = setup();

        write_token(&manager, TOKEN);

        fs::set_permissions(manager.session_path(), fs::Permissions::from_mode(0o644)).unwrap();

        manager.save(OTHER_TOKEN).unwrap();

        let permissions = fs::metadata(manager.session_path()).unwrap().permissions();

        assert_eq!(permissions.mode() & 0o777, 0o600);

        assert_eq!(manager.load().unwrap().as_deref(), Some(OTHER_TOKEN));
    }

    #[cfg(unix)]
    #[test]
    fn save_preserves_secure_file_permissions() {
        let (_dir, manager) = setup();

        manager.save(TOKEN).unwrap();
        manager.save(OTHER_TOKEN).unwrap();

        let permissions = fs::metadata(manager.session_path()).unwrap().permissions();

        assert_eq!(permissions.mode() & 0o777, 0o600);
    }
}
