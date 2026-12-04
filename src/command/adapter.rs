use crate::cli::AdapterCommand;
use crate::config::Config;
use std::path::Path;

pub fn execute(
    args: AdapterCommand,
    config: &mut Config,
    config_path: &Path,
) -> Result<(), anyhow::Error> {
    todo!()
}
