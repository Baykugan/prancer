use clap::Parser;

pub mod adapter;
pub mod cli;
pub mod command;
pub mod config;
pub mod paths;

fn main() -> anyhow::Result<()> {
    let cli = cli::Cli::parse();
    command::execute(cli.command)
}
