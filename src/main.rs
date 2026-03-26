mod cli;
mod config;
mod db;
mod downloader;

use chrono::DateTime;
use clap::Parser;
use cli::{Cli, Commands};
use comfy_table::Table;
use config::Config;
use db::Db;
use std::process;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    Config::maybe_create_global_default();
    let config = Config::load();
    let cli = Cli::parse();

    if let Some(Commands::Init) = cli.command {
        let path = db::get_local_db_path();
        Db::new(&path).await?;
        println!("Initialized local database at {}", path.display());
        return Ok(());
    }

    let db_path = match db::get_db_path() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Error getting database path: {}", e);
            process::exit(1);
        }
    };

    let database = Db::new(&db_path).await?;

    if let Some(url) = cli.url {
        let (cleaned, hash) = downloader::clean_url_and_hash(&url, &config)?;
        let existing = database.get_by_hash(&hash).await?;
        let id = if let Some(rec) = existing {
            if rec.status == "done" {
                println!("File already downloaded. Skipping.");
                return Ok(());
            } else if rec.status == "in-progress" {
                println!("File is already downloading.");
                return Ok(());
            } else if rec.status == "error" {
                println!("Retrying errored download...");
            }
            rec.id
        } else {
            database.add_download(&hash, &cleaned).await?
        };
        if let Err(e) = downloader::start_download(&database, &config, id, &url).await {
            eprintln!("Download failed: {}", e);
        }
        return Ok(());
    }

    match cli.command {
        Some(Commands::List) => {
            let records = database.list_downloads().await?;
            let mut table = Table::new();
            table.set_header(vec!["ID", "URL", "Status", "Created At"]);
            for rec in records {
                let created_str = if let Some(dt) = DateTime::from_timestamp(rec.created_at, 0) {
                    dt.format("%Y-%m-%d %H:%M:%S").to_string()
                } else {
                    rec.created_at.to_string()
                };

                table.add_row(vec![
                    rec.id.to_string(),
                    rec.url,
                    rec.status,
                    created_str,
                ]);
            }
            println!("{table}");
        }
        Some(Commands::Remove { id_or_url }) => {
            if let Some(rec) = database.get_by_id_or_url(&id_or_url).await? {
                database.remove_download(rec.id).await?;
                println!("Removed download: {}", rec.url);
            } else {
                println!("Not found: {}", id_or_url);
            }
        }
        Some(Commands::Try { id_or_url }) => {
            if let Err(e) = downloader::retry_download(&database, &config, &id_or_url).await {
                eprintln!("Error retrying download: {}", e);
            }
        }
        Some(Commands::Start) => {
            let pending = database.get_pending().await?;
            if pending.is_empty() {
                println!("No pending downloads found.");
            }
            for rec in pending {
                println!("Starting download: {}", rec.url);
                if let Err(e) = downloader::start_download(&database, &config, rec.id, &rec.url).await {
                    eprintln!("Failed to download {}: {}", rec.url, e);
                    if e.to_string() == "Interrupted" {
                        break;
                    }
                }
            }
        }
        Some(Commands::Add { url }) => {
            let (cleaned, hash) = downloader::clean_url_and_hash(&url, &config)?;
            let existing = database.get_by_hash(&hash).await?;
            if existing.is_none() {
                database.add_download(&hash, &cleaned).await?;
                println!("Added pending download: {}", cleaned);
            } else {
                println!("Already exists: {}", cleaned);
            }
        }
        Some(Commands::Clear) => {
            database.clear_all().await?;
            println!("Cleared all download records.");
        }
        _ => {
            // No command and no URL
            println!("Please provide a URL or a subcommand. Use dlm --help for usage.");
        }
    }

    Ok(())
}
