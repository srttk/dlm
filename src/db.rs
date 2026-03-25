use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DownloadRecord {
    pub id: i64,
    pub hash: String,
    pub url: String,
    pub status: String,
    pub output_path: Option<String>,
    pub error_message: Option<String>,
    pub created_at: i64,
    pub completed_at: Option<i64>,
}

pub struct Db {
    pool: SqlitePool,
}

impl Db {
    pub async fn new(db_path: &Path) -> anyhow::Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(db_path)
            .create_if_missing(true);
        let pool = SqlitePool::connect_with(options).await?;

        // init schema
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS downloads (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                hash TEXT UNIQUE NOT NULL,
                url TEXT NOT NULL,
                status TEXT NOT NULL,
                output_path TEXT,
                error_message TEXT,
                created_at INTEGER NOT NULL,
                completed_at INTEGER
            );"
        )
        .execute(&pool)
        .await?;

        // Try to drop old columns if they exist (ignore errors)
        let _ = sqlx::query("ALTER TABLE downloads DROP COLUMN file_size").execute(&pool).await;
        let _ = sqlx::query("ALTER TABLE downloads DROP COLUMN mime_type").execute(&pool).await;

        Ok(Self { pool })
    }

    pub async fn add_download(&self, hash: &str, url: &str) -> anyhow::Result<i64> {
        let now = chrono::Utc::now().timestamp();
        let result = sqlx::query(
            "INSERT INTO downloads (hash, url, status, created_at) VALUES (?, ?, ?, ?)"
        )
        .bind(hash)
        .bind(url)
        .bind("pending")
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_rowid())
    }

    pub async fn get_by_hash(&self, hash: &str) -> anyhow::Result<Option<DownloadRecord>> {
        let row = sqlx::query_as::<_, DownloadRecord>(
            "SELECT * FROM downloads WHERE hash = ?"
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row)
    }

    pub async fn get_by_id_or_url(&self, id_or_url: &str) -> anyhow::Result<Option<DownloadRecord>> {
        if let Ok(id) = id_or_url.parse::<i64>() {
            let row = sqlx::query_as::<_, DownloadRecord>(
                "SELECT * FROM downloads WHERE id = ?"
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
            if row.is_some() {
                return Ok(row);
            }
        }
        
        let row = sqlx::query_as::<_, DownloadRecord>(
            "SELECT * FROM downloads WHERE url = ?"
        )
        .bind(id_or_url)
        .fetch_optional(&self.pool)
        .await?;
        
        Ok(row)
    }

    pub async fn list_downloads(&self) -> anyhow::Result<Vec<DownloadRecord>> {
        let rows = sqlx::query_as::<_, DownloadRecord>(
            "SELECT * FROM downloads ORDER BY created_at DESC"
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows)
    }

    pub async fn update_status(&self, id: i64, status: &str) -> anyhow::Result<()> {
        sqlx::query("UPDATE downloads SET status = ? WHERE id = ?")
            .bind(status)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn update_done(&self, id: i64) -> anyhow::Result<()> {
        let now = chrono::Utc::now().timestamp();
        sqlx::query("UPDATE downloads SET status = 'done', completed_at = ? WHERE id = ?")
            .bind(now)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn update_error(&self, id: i64, err: &str) -> anyhow::Result<()> {
        sqlx::query("UPDATE downloads SET status = 'error', error_message = ? WHERE id = ?")
            .bind(err)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn remove_download(&self, id: i64) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM downloads WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn clear_all(&self) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM downloads")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_pending(&self) -> anyhow::Result<Vec<DownloadRecord>> {
        let rows = sqlx::query_as::<_, DownloadRecord>(
            "SELECT * FROM downloads WHERE status = 'pending' ORDER BY created_at ASC"
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }
}

pub fn get_local_db_path() -> PathBuf {
    PathBuf::from("dlm-data.db")
}

pub fn get_db_path() -> anyhow::Result<PathBuf> {
    let local_db = PathBuf::from("dlm-data.db");
    if local_db.exists() {
        return Ok(local_db.clone());
    }

    if let Some(home) = dirs::home_dir() {
        let global_db = home.join("dlm-data.db");
        return Ok(global_db);
    }

    anyhow::bail!("Could not determine dynamic database path")
}
