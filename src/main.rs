use clap::Parser;

pub mod adapter;
pub mod aoc;
pub mod cli;
pub mod command;
pub mod config;
pub mod paths;
pub mod session;
pub mod storage;
#[cfg(test)]
mod test_utils;

fn main() -> anyhow::Result<()> {
    let cli = cli::Cli::parse();
    command::execute(cli.command)
}
