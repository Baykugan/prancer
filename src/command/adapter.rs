use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};

use crate::cli::AdapterCommand;
use crate::config::Config;

pub fn execute(args: AdapterCommand, config: &mut Config, config_path: &Path) -> Result<()> {
    match args {
        AdapterCommand::Add {
            language,
            executable,
        } => add(config, config_path, language, executable),

        AdapterCommand::List => list(config),

        AdapterCommand::Remove { language } => remove(config, config_path, &language),
    }
}

fn add(
    config: &mut Config,
    config_path: &Path,
    language: String,
    executable: PathBuf,
) -> Result<()> {
    ensure!(
        !language.trim().is_empty(),
        "Language identifier must not be empty"
    );

    let executable = executable
        .canonicalize()
        .with_context(|| format!("Failed to resolve adapter path: {}", executable.display()))?;

    validate_executable(&executable)?;

    if let Some(existing) = config.adapter(&language) {
        ensure!(
            existing == executable,
            "Adapter for {language} is already registered at {}",
            existing.display()
        );

        println!("Adapter for {language} is already registered");
        return Ok(());
    }

    let message = format!("Registered adapter: {language} -> {}", executable.display());

    config.set_adapter(language, executable);
    config.save(config_path)?;

    println!("{message}");

    Ok(())
}

fn list(config: &Config) -> Result<()> {
    let mut adapters = config.adapters().peekable();

    if adapters.peek().is_none() {
        println!("No registered adapters");
        return Ok(());
    }

    for (language, executable) in adapters {
        println!("{language}\t{}", executable.display());
    }
    Ok(())
}

fn remove(config: &mut Config, config_path: &Path, language: &str) -> Result<()> {
    ensure!(
        config.adapter(language).is_some(),
        "No registered adapter for {language}"
    );

    config.remove_adapter(language);
    config.save(config_path)?;

    println!("Removed adapter: {language}");

    Ok(())
}

fn validate_executable(path: &Path) -> Result<()> {
    let metadata = path
        .metadata()
        .with_context(|| format!("Failed to read adapter metadata: {}", path.display()))?;

    ensure!(
        metadata.is_file(),
        "Adapter must be a file: {}",
        path.display()
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        ensure!(
            metadata.permissions().mode() & 0o111 != 0,
            "Adapter is not executable: {}",
            path.display()
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::lock_process;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::{TempDir, tempdir};

    fn setup() -> (TempDir, Config, PathBuf) {
        let dir = tempdir().unwrap();
        let config_path = dir.path().join("config.toml");

        (dir, Config::default(), config_path)
    }

    fn mock_executable(dir: &TempDir, name: &str) -> PathBuf {
        let path = dir.path().join(name);

        fs::write(&path, "#!/bin/sh\n").unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }

        path.canonicalize().unwrap()
    }

    #[test]
    fn add_adapter() {
        let _guard = lock_process();
        let (dir, mut config, config_path) = setup();
        let executable = mock_executable(&dir, "adapter");

        execute(
            AdapterCommand::Add {
                language: "haskell".into(),
                executable: executable.clone(),
            },
            &mut config,
            &config_path,
        )
        .unwrap();

        assert_eq!(config.adapter("haskell"), Some(executable.as_path()));

        let saved = Config::load(&config_path).unwrap();

        assert_eq!(saved.adapter("haskell"), Some(executable.as_path()));
    }

    #[test]
    fn add_existing_adapter() {
        let _guard = lock_process();
        let (dir, mut config, config_path) = setup();
        let executable = mock_executable(&dir, "adapter");

        config.set_adapter("haskell".into(), executable.clone());
        config.save(&config_path).unwrap();

        let original = fs::read(&config_path).unwrap();

        execute(
            AdapterCommand::Add {
                language: "haskell".into(),
                executable: executable.clone(),
            },
            &mut config,
            &config_path,
        )
        .unwrap();

        assert_eq!(config.adapter("haskell"), Some(executable.as_path()));

        assert_eq!(fs::read(&config_path).unwrap(), original);
    }

    #[test]
    fn add_conflicting_adapter() {
        let _guard = lock_process();
        let (dir, mut config, config_path) = setup();

        let existing = mock_executable(&dir, "existing");
        let replacement = mock_executable(&dir, "replacement");

        config.set_adapter("haskell".into(), existing.clone());
        config.save(&config_path).unwrap();

        let error = execute(
            AdapterCommand::Add {
                language: "haskell".into(),
                executable: replacement,
            },
            &mut config,
            &config_path,
        )
        .unwrap_err();

        assert!(
            error.to_string().contains("already registered"),
            "Unexpected error: {error:#}"
        );

        assert_eq!(config.adapter("haskell"), Some(existing.as_path()));

        let saved = Config::load(&config_path).unwrap();

        assert_eq!(saved.adapter("haskell"), Some(existing.as_path()));
    }

    #[test]
    fn add_missing_adapter() {
        let (dir, mut config, config_path) = setup();

        let error = execute(
            AdapterCommand::Add {
                language: "haskell".into(),
                executable: dir.path().join("missing"),
            },
            &mut config,
            &config_path,
        )
        .unwrap_err();

        assert!(
            error.to_string().contains("Failed to resolve adapter path"),
            "Unexpected error: {error:#}"
        );

        assert!(config.adapter("haskell").is_none());
        assert!(!config_path.exists());
    }

    #[test]
    fn add_directory_as_adapter() {
        let (dir, mut config, config_path) = setup();

        let error = execute(
            AdapterCommand::Add {
                language: "haskell".into(),
                executable: dir.path().to_path_buf(),
            },
            &mut config,
            &config_path,
        )
        .unwrap_err();

        assert!(
            error.to_string().contains("Adapter must be a file"),
            "Unexpected error: {error:#}"
        );

        assert!(config.adapter("haskell").is_none());
        assert!(!config_path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn add_non_executable_adapter() {
        use std::os::unix::fs::PermissionsExt;

        let _guard = lock_process();
        let (dir, mut config, config_path) = setup();
        let executable = dir.path().join("adapter");

        fs::write(&executable, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o644)).unwrap();

        let error = execute(
            AdapterCommand::Add {
                language: "haskell".into(),
                executable,
            },
            &mut config,
            &config_path,
        )
        .unwrap_err();

        assert!(
            error.to_string().contains("Adapter is not executable"),
            "Unexpected error: {error:#}"
        );

        assert!(config.adapter("haskell").is_none());
        assert!(!config_path.exists());
    }

    #[test]
    fn add_empty_language() {
        let _guard = lock_process();
        let (dir, mut config, config_path) = setup();
        let executable = mock_executable(&dir, "adapter");

        for language in ["", " ", "\t"] {
            let error = execute(
                AdapterCommand::Add {
                    language: language.into(),
                    executable: executable.clone(),
                },
                &mut config,
                &config_path,
            )
            .unwrap_err();

            assert!(
                error
                    .to_string()
                    .contains("Language identifier must not be empty"),
                "Unexpected error: {error:#}"
            );
        }

        assert_eq!(config.adapters().count(), 0);
        assert!(!config_path.exists());
    }

    #[test]
    fn list_adapters() {
        let _guard = lock_process();
        let (dir, mut config, config_path) = setup();
        let executable = mock_executable(&dir, "adapter");

        config.set_adapter("haskell".into(), executable.clone());

        execute(AdapterCommand::List, &mut config, &config_path).unwrap();

        assert_eq!(config.adapter("haskell"), Some(executable.as_path()));

        assert_eq!(config.adapters().count(), 1);
        assert!(!config_path.exists());
    }

    #[test]
    fn list_empty_adapters() {
        let (_dir, mut config, config_path) = setup();

        execute(AdapterCommand::List, &mut config, &config_path).unwrap();

        assert_eq!(config.adapters().count(), 0);
        assert!(!config_path.exists());
    }

    #[test]
    fn remove_adapter() {
        let _guard = lock_process();
        let (dir, mut config, config_path) = setup();
        let executable = mock_executable(&dir, "adapter");

        config.set_adapter("haskell".into(), executable.clone());
        config.save(&config_path).unwrap();

        execute(
            AdapterCommand::Remove {
                language: "haskell".into(),
            },
            &mut config,
            &config_path,
        )
        .unwrap();

        assert!(config.adapter("haskell").is_none());

        let saved = Config::load(&config_path).unwrap();

        assert!(saved.adapter("haskell").is_none());

        // Removing a registration must not delete the executable.
        assert!(executable.exists());
    }

    #[test]
    fn remove_unknown_adapter() {
        let (_dir, mut config, config_path) = setup();

        let error = execute(
            AdapterCommand::Remove {
                language: "haskell".into(),
            },
            &mut config,
            &config_path,
        )
        .unwrap_err();

        assert_eq!(error.to_string(), "No registered adapter for haskell");

        assert_eq!(config.adapters().count(), 0);
        assert!(!config_path.exists());
    }
}
