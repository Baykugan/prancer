mod adapter;
mod run;

use anyhow::{Context, Result};

use crate::cli::Command;
use crate::config::Config;
use crate::paths::Paths;
use crate::storage::manager::StorageManager;

pub fn execute(command: Command) -> Result<()> {
    let paths = Paths::new().context("Failed to resolve application directories")?;

    let config_path = paths.config_file();
    let mut config = Config::load(&config_path)?;
    let storage = StorageManager::new(paths.puzzles_dir());

    match command {
        Command::Adapter(args) => adapter::execute(args, &mut config, &config_path),
        Command::Run(args) => run::execute(args, &config, &storage),
    }
}
