use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub defaults: Defaults,
    adapters: BTreeMap<String, PathBuf>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Defaults {
    pub session: Option<String>,
    pub language: Option<String>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(content) => toml::from_str(&content)
                .context("Invalid configuration"),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                Ok(Self::default())
            }
            Err(err) => Err(err).context("Failed to read configuration"),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let content = toml::to_string_pretty(self)?;
        fs::write(path, content)?;

        Ok(())
    }

    pub fn adapter(&self, language: &str) -> Option<&Path> {
        self.adapters.get(language).map(PathBuf::as_path)
    }

    pub fn set_adapter(&mut self, language: String, path: PathBuf) {
        self.adapters.insert(language, path);
    }

    pub fn remove_adapter(&mut self, language: &str) {
        self.adapters.remove(language);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn load_missing_config_returns_default() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("config.toml");

        let config = Config::load(&path)?;

        assert!(config.defaults.session.is_none());
        assert!(config.defaults.language.is_none());
        assert!(config.adapters.is_empty());
        assert!(!path.exists());

        Ok(())
    }

    #[test]
    fn load_valid_config() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("config.toml");

        fs::write(
            &path,
            r#"
[defaults]
session = "personal"
language = "haskell"

[adapters]
haskell = "/path/to/haskell-adapter"
"#,
        )?;

        let config = Config::load(&path)?;

        assert_eq!(config.defaults.session.as_deref(), Some("personal"));
        assert_eq!(config.defaults.language.as_deref(), Some("haskell"));
        assert_eq!(
            config.adapter("haskell"),
            Some(Path::new("/path/to/haskell-adapter"))
        );

        Ok(())
    }

    #[test]
    fn load_invalid_config_returns_error() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("config.toml");

        fs::write(&path, "[invalid")?;

        assert!(Config::load(&path).is_err());

        Ok(())
    }

    #[test]
    fn save_and_load_roundtrip() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("prancer/config.toml");

        let mut config = Config::default();

        config.defaults.session = Some("personal".into());
        config.defaults.language = Some("haskell".into());
        config.set_adapter(
            "haskell".into(),
            PathBuf::from("/path/to/haskell-adapter"),
        );

        config.save(&path)?;

        let loaded = Config::load(&path)?;

        assert_eq!(loaded.defaults.session, config.defaults.session);
        assert_eq!(loaded.defaults.language, config.defaults.language);
        assert_eq!(loaded.adapters, config.adapters);

        Ok(())
    }

    #[test]
    fn adapter_registration() {
        let mut config = Config::default();

        assert!(config.adapter("haskell").is_none());

        config.set_adapter(
            "haskell".into(),
            PathBuf::from("/old/adapter"),
        );

        assert_eq!(
            config.adapter("haskell"),
            Some(Path::new("/old/adapter"))
        );

        config.set_adapter(
            "haskell".into(),
            PathBuf::from("/new/adapter"),
        );

        assert_eq!(
            config.adapter("haskell"),
            Some(Path::new("/new/adapter"))
        );

        config.remove_adapter("haskell");

        assert!(config.adapter("haskell").is_none());
    }
}