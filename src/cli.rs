use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(version, about = "A language-agnostic Advent of Code CLI")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Manage registered language adapters
    #[command(subcommand)]
    Adapter(AdapterCommand),

    /// Manage Advent of Code authentication
    #[command(subcommand)]
    Session(SessionCommand),

    /// Execute a puzzle solution
    Run(RunArgs),
}

#[derive(Debug, Subcommand)]
pub enum AdapterCommand {
    /// Register a language adapter
    Add {
        /// Language identifier
        language: String,

        /// Path to the adapter executable
        executable: PathBuf,
    },

    /// List registered adapters
    List,

    /// Remove a registered adapter
    Remove {
        /// Language identifier
        language: String,
    },
}
#[derive(Debug, Args)]
pub struct RunArgs {
    /// Language adapter to use
    #[arg(short, long)]
    pub language: Option<String>,

    /// Advent of Code event year
    #[arg(short, long)]
    pub year: u32,

    /// Puzzle day
    #[arg(short, long)]
    pub day: u32,

    /// Puzzle part
    #[arg(short, long)]
    pub part: u32,

    /// Solution variant
    #[arg(short, long, default_value = "default")]
    pub variant: String,

    /// Override the stored puzzle input
    #[arg(short, long)]
    pub input: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// Set or replace the session token
    Set,

    /// Show whether a session token is configured
    Status {
        /// Validate the session with Advent of Code
        #[arg(long)]
        check: bool,
    },

    /// Remove the stored session token
    Remove,
}
