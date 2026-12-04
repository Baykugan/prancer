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
