use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use std::collections::HashSet;
use std::path::Path;

use crate::util::same_file::lower;

/// The list on Home shows at most this many (`recentFilesStore.ts`).
const MAX_RECENT_FILES: i64 = 24;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RecentFile {
    pub path: String,
    pub display_name: String,
    pub last_opened_at: DateTime<Utc>,
    pub page_count: Option<i64>,
    pub size_bytes: Option<i64>,
}

/// Puts the file on top of the list. A file has one row, so a row with
/// another spelling of its path goes, and the list keeps the newest files.
pub async fn add_recent(pool: &SqlitePool, f: &RecentFile) -> Result<()> {
    let mut tx = pool.begin().await?;
    // The first statement writes, so a second open file waits here and does
    // not read a list that is about to change.
    sqlx::query(
        r#"INSERT INTO recent_files (path, display_name, last_opened_at, page_count, size_bytes)
           VALUES (?, ?, ?, ?, ?)
           ON CONFLICT(path) DO UPDATE SET
             display_name = excluded.display_name,
             last_opened_at = excluded.last_opened_at,
             page_count = excluded.page_count,
             size_bytes = excluded.size_bytes"#,
    )
    .bind(&f.path)
    .bind(&f.display_name)
    .bind(f.last_opened_at)
    .bind(f.page_count)
    .bind(f.size_bytes)
    .execute(&mut *tx)
    .await?;
    for twin in spellings(&mut tx, &f.path).await? {
        if twin != f.path {
            delete_row(&mut tx, &twin).await?;
        }
    }
    sqlx::query(
        "DELETE FROM recent_files WHERE path NOT IN
         (SELECT path FROM recent_files ORDER BY last_opened_at DESC LIMIT ?)",
    )
    .bind(MAX_RECENT_FILES)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// The newest files first. A list from before can hold two spellings of one
/// path; the newer one shows.
pub async fn list_recent(pool: &SqlitePool, limit: i64) -> Result<Vec<RecentFile>> {
    let rows = sqlx::query_as::<_, (String, String, DateTime<Utc>, Option<i64>, Option<i64>)>(
        "SELECT path, display_name, last_opened_at, page_count, size_bytes
         FROM recent_files ORDER BY last_opened_at DESC",
    )
    .fetch_all(pool)
    .await?;
    let mut seen = HashSet::new();
    Ok(rows
        .into_iter()
        .filter(|(path, ..)| seen.insert(lower(Path::new(path))))
        .take(usize::try_from(limit).unwrap_or(0))
        .map(
            |(path, display_name, last_opened_at, page_count, size_bytes)| RecentFile {
                path,
                display_name,
                last_opened_at,
                page_count,
                size_bytes,
            },
        )
        .collect())
}

/// Takes the file out of the list, in each spelling. The file stays.
pub async fn remove_recent(pool: &SqlitePool, path: &str) -> Result<()> {
    let mut db = pool.acquire().await?;
    for spelling in spellings(&mut db, path).await? {
        delete_row(&mut db, &spelling).await?;
    }
    Ok(())
}

/// The paths in the list that name the same file as `path`. SQLite lowers
/// only the letters A to Z, so the comparison is here.
async fn spellings(db: &mut SqliteConnection, path: &str) -> Result<Vec<String>> {
    let key = lower(Path::new(path));
    let mut paths: Vec<String> = sqlx::query_scalar("SELECT path FROM recent_files")
        .fetch_all(db)
        .await?;
    paths.retain(|other| lower(Path::new(other)) == key);
    Ok(paths)
}

async fn delete_row(db: &mut SqliteConnection, path: &str) -> Result<()> {
    sqlx::query("DELETE FROM recent_files WHERE path = ?")
        .bind(path)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn clear_recent(pool: &SqlitePool) -> Result<()> {
    sqlx::query("DELETE FROM recent_files")
        .execute(pool)
        .await?;
    Ok(())
}
