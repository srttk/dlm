use crate::config::Config;
use crate::db::Db;
use md5;
use tokio::process::Command;
use url::Url;

pub fn clean_url_and_hash(raw_url: &str, config: &Config) -> anyhow::Result<(String, String)> {
    let mut parsed = Url::parse(raw_url)?;

    let mut pairs_to_keep = Vec::new();
    let has_query = parsed.query().is_some();
    for (key, value) in parsed.query_pairs() {
        if !config.ignore_url_query_params.contains(&key.to_string()) {
            pairs_to_keep.push((key.into_owned(), value.into_owned()));
        }
    }

    if has_query {
        if pairs_to_keep.is_empty() {
            parsed.set_query(None);
        } else {
            parsed.query_pairs_mut().clear();
            for (key, value) in &pairs_to_keep {
                parsed.query_pairs_mut().append_pair(key, value);
            }
        }
    }

    let cleaned_url = parsed.to_string();
    let digest = md5::compute(cleaned_url.as_bytes());
    let hash = format!("{:x}", digest);

    Ok((cleaned_url, hash))
}

pub async fn start_download(db: &Db, config: &Config, id: i64, url: &str) -> anyhow::Result<()> {
    db.update_status(id, "in-progress").await?;

    let parsed = Url::parse(url)?;
    let hostname = parsed.host_str().unwrap_or("").to_string();

    // Check if blocked
    for blocked in &config.blocked {
        if hostname.contains(blocked) {
            db.update_error(id, &format!("Hostname blocked: {}", blocked)).await?;
            anyhow::bail!("Hostname blocked: {}", blocked);
        }
    }

    let mut use_yt_dlp = false;
    for video_site in &config.video {
        if hostname.contains(video_site) {
            use_yt_dlp = true;
            break;
        }
    }

    let result = if use_yt_dlp {
        run_yt_dlp(url).await
    } else {
        run_wget(url).await
    };

    match result {
        Ok(_) => {
            db.update_done(id).await?;
            Ok(())
        }
        Err(e) => {
            db.update_error(id, &e.to_string()).await?;
            Err(e)
        }
    }
}

async fn run_yt_dlp(url: &str) -> anyhow::Result<()> {
    let mut child = Command::new("yt-dlp")
        .arg(url)
        .spawn()?;

    let status = child.wait().await?;

    if status.success() {
        Ok(())
    } else {
        anyhow::bail!("yt-dlp failed with status: {}", status)
    }
}

async fn run_wget(url: &str) -> anyhow::Result<()> {
    let mut child = Command::new("wget")
        .arg(url)
        .spawn()?;

    let status = child.wait().await?;

    if status.success() {
        Ok(())
    } else {
        anyhow::bail!("wget failed with status: {}", status)
    }
}

// Retries a download given the database and config
pub async fn retry_download(db: &Db, config: &Config, id_or_url: &str) -> anyhow::Result<()> {
    let record = db.get_by_id_or_url(id_or_url).await?;
    if let Some(rec) = record {
        if rec.status == "error" || rec.status == "pending" {
            println!("Retrying download for: {}", rec.url);
            start_download(db, config, rec.id, &rec.url).await?;
        } else {
            println!("Download is already in status: {}", rec.status);
        }
        Ok(())
    } else {
        anyhow::bail!("Download not found for: {}", id_or_url)
    }
}
