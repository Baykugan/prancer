mod adapter;
mod run;
mod session;

use crate::aoc::throttle::RequestThrottle;
use crate::cli::Command;
use crate::config::Config;
use crate::paths::Paths;
use crate::session::SessionManager;
use crate::storage::manager::StorageManager;
use anyhow::{Context, Result};

pub fn execute(command: Command) -> Result<()> {
    let paths = Paths::new().context("Failed to resolve application directories")?;

    let config_path = paths.config_file();
    let mut config = Config::load(&config_path)?;

    let storage = StorageManager::new(paths.puzzles_dir());
    let sessions = SessionManager::new(paths.sessions_dir());
    let throttle = RequestThrottle::new(paths.throttle_file());

    match command {
        Command::Adapter(args) => adapter::execute(args, &mut config, &config_path),
        Command::Run(args) => run::execute(args, &config, &storage),
        Command::Session(args) => session::execute(args, &sessions, throttle),
    }
}
