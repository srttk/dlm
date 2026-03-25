use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "dlm", about = "Download manager CLI")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// The URL to download
    pub url: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// List all downloads
    List,
    /// Remove a download by id or url
    Remove { id_or_url: String },
    /// Retry a failed or pending download
    Try { id_or_url: String },
    /// Initialize a new dlm-data.db file in the current directory
    Init,
    /// Start all pending downloads
    Start,
    /// Add a new URL to the database without starting it immediately
    Add { url: String },
    /// Clear all entries from the database
    Clear,
}
