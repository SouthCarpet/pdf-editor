//! The commands of the timed save (plan 177 A3 P4): the base copy, the
//! stamp of a file and the signature check. The save itself goes through
//! `commands::workspace::save_document`, as each other save.
use crate::error::{AppError, AppResult};
use crate::persistence::autosave::all_autosave_records;
use crate::services::signature_check::{self, SignatureState};
use crate::util::base_copies::{self, BaseCopy};
use crate::util::file_stamp::FileStamp;
use crate::util::paths::base_copies_dir;
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(AppError::join)?
}

/// Copies the user's file as it is before the first timed save.
#[tauri::command]
#[specta::specta]
pub async fn make_base_copy(source_path: String) -> AppResult<BaseCopy> {
    let dir = base_copies_dir()?;
    blocking(move || base_copies::make_base_copy_in(&dir, Path::new(&source_path))).await
}

/// Refuses each path that is not a base copy directly in its folder.
#[tauri::command]
#[specta::specta]
pub async fn delete_base_copy(path: String) -> AppResult<()> {
    let dir = base_copies_dir()?;
    blocking(move || base_copies::delete_base_copy_in(&dir, &path)).await
}

#[tauri::command]
#[specta::specta]
pub async fn file_stamp(path: String) -> AppResult<FileStamp> {
    blocking(move || Ok(FileStamp::of(Path::new(&path))?)).await
}

/// True when no save may replace the file at `path`, because it holds a
/// signature. `last_save` is the stamp of the file after the last save of the
/// document that asks, or null. Every write asks the same rule again.
#[tauri::command]
#[specta::specta]
pub async fn signed_file_is_kept(path: String, last_save: Option<FileStamp>) -> AppResult<bool> {
    blocking(move || signed_file_is_kept_now(Path::new(&path), last_save)).await
}

pub fn signed_file_is_kept_now(path: &Path, last_save: Option<FileStamp>) -> AppResult<bool> {
    let is_own_copy = last_save.is_some() && FileStamp::of(path).ok() == last_save;
    Ok(signature_check::is_kept(path, is_own_copy)?)
}

/// What the signatures say about the file. `None` when it holds none.
#[tauri::command]
#[specta::specta]
pub async fn signature_state(path: String) -> AppResult<Option<SignatureState>> {
    blocking(move || Ok(signature_check::signature_state(Path::new(&path))?)).await
}

/// The longest that the exit of the app waits for the base copies.
pub const EXIT_CLEANUP_LIMIT: Duration = Duration::from_secs(2);

/// At app start and at app exit: deletes the base copies that no recovery
/// record names.
pub async fn clear_base_copies(pool: SqlitePool) {
    let cleared = match base_copies_dir() {
        Ok(dir) => clear_base_copies_in(dir, &pool).await,
        Err(error) => Err(error.into()),
    };
    log_not_cleared(cleared);
}

fn log_not_cleared(cleared: AppResult<()>) {
    if let Err(error) = cleared {
        tracing::warn!(target: "workspace", "could not clear the base copies: {error}");
    }
}

/// The cleanup of the start once more, at the exit of the app: a window that
/// closes with nothing unsaved changes no store, so the front end deletes no
/// copy then. It waits at most `limit`, so the app always ends. It takes the
/// pool, so a second exit event does nothing.
pub fn clear_base_copies_at_exit(pool: &mut Option<SqlitePool>, dir: PathBuf, limit: Duration) {
    let Some(pool) = pool.take() else {
        return;
    };
    // The run loop is inside the runtime of `main`, where `block_on` panics:
    // the cleanup runs on the runtime of Tauri, and this thread waits.
    let (done, finished) = mpsc::channel();
    tauri::async_runtime::spawn(async move {
        log_not_cleared(clear_base_copies_in(dir, &pool).await);
        let _ = done.send(());
    });
    if finished.recv_timeout(limit).is_err() {
        tracing::warn!(target: "workspace", "the base copies were not cleared in {limit:?}");
    }
}

/// The files are listed before the records are read, so a copy that appears
/// in between is not in the list and stays. When the records cannot be read,
/// nothing is deleted.
async fn clear_base_copies_in(dir: PathBuf, pool: &SqlitePool) -> AppResult<()> {
    let folder = dir.clone();
    let names = blocking(move || Ok(base_copies::list_base_copies_in(&folder)?)).await?;
    if names.is_empty() {
        return Ok(());
    }
    let records = all_autosave_records(pool).await?;
    blocking(move || Ok(base_copies::delete_unnamed_in(&dir, &names, &records)?)).await?;
    Ok(())
}

#[cfg(test)]
#[path = "timed_save_tests.rs"]
mod tests;
