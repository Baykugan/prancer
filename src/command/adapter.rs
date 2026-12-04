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
