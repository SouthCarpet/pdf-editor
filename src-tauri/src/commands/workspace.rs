// Phase 10 Task 57: open_document + save_document.
//
// Delta N (resolved on MSVC): `#[tauri::command] #[specta::specta]` are
// placed directly here in the lib. No main.rs wrapper needed.
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::persistence::recent_files::{add_recent, RecentFile};
use crate::services::workspace::{inspect_document, OpenedDocument};
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::State;

#[tauri::command]
#[specta::specta]
pub async fn open_document(state: State<'_, AppState>, path: String) -> AppResult<OpenedDocument> {
    let p = PathBuf::from(&path);
    let opened = tokio::task::spawn_blocking(move || inspect_document(&p))
        .await
        .map_err(|e| AppError::Internal {
            detail: format!("join: {e}"),
        })??;

    let display_name = PathBuf::from(&opened.path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    add_recent(
        &state.pool,
        &RecentFile {
            path: opened.path.clone(),
            display_name,
            last_opened_at: Utc::now(),
            page_count: Some(opened.page_count as i64),
            size_bytes: Some(opened.size_bytes as i64),
        },
    )
    .await
    .map_err(|e| AppError::Internal {
        detail: format!("{e:#}"),
    })?;

    Ok(opened)
}

#[tauri::command]
#[specta::specta]
pub async fn save_document(
    _state: State<'_, AppState>,
    source_path: String,
    target_path: String,
) -> AppResult<()> {
    // Plan 177 A1: temp file next to the target, then a rename, so a failed
    // save leaves the user's file as it was.
    tokio::task::spawn_blocking(move || {
        crate::util::atomic_write::copy_replace(
            std::path::Path::new(&source_path),
            std::path::Path::new(&target_path),
        )
    })
    .await
    .map_err(|e| AppError::Internal {
        detail: format!("join: {e}"),
    })??;
    Ok(())
}

// ---- Plan 177 A1: the app work folder (`paths::work_dir`) ----
//
// The tools write their intermediate files here, never next to the user's
// file. The front end asks for a path, runs the tool into it and deletes
// the files when the run ends; `clear_work_dir` at app start deletes what a
// crash left behind.

/// A work file older than this is left over from an earlier run.
const WORK_FILE_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const WORK_LABEL_MAX_LEN: usize = 32;

/// A new, unique `<label>-<uuid>.pdf` path in the work folder. `label` is
/// `[a-z0-9_-]{1,32}`.
#[tauri::command]
#[specta::specta]
pub async fn work_file_path(label: String) -> AppResult<String> {
    let dir = crate::util::paths::work_dir()?;
    let path = work_file_path_in(&dir, &label)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Deletes work files. Refuses the whole list, and deletes nothing, when one
/// path is not a file directly in the work folder (a link is refused, never
/// followed). A path whose file does not exist is skipped.
#[tauri::command]
#[specta::specta]
pub async fn delete_work_files(paths: Vec<String>) -> AppResult<()> {
    let dir = crate::util::paths::work_dir()?;
    tokio::task::spawn_blocking(move || delete_work_files_in(&dir, &paths))
        .await
        .map_err(|e| AppError::Internal {
            detail: format!("join: {e}"),
        })?
}

/// At app start: deletes work files older than 24 hours.
pub fn clear_work_dir() {
    let cleared = crate::util::paths::work_dir()
        .map_err(|error| format!("{error:#}"))
        .and_then(|dir| clear_work_dir_in(&dir, SystemTime::now()).map_err(|e| e.to_string()));
    if let Err(error) = cleared {
        tracing::warn!(target: "workspace", "could not clear the work folder: {error}");
    }
}

pub(crate) fn work_file_path_in(dir: &Path, label: &str) -> AppResult<PathBuf> {
    if !is_work_label(label) {
        return Err(AppError::InvalidArgument {
            detail: format!("work file label {label:?} is not [a-z0-9_-]{{1,32}}"),
        });
    }
    Ok(dir.join(format!("{label}-{}.pdf", random_uuid())))
}

fn is_work_label(label: &str) -> bool {
    let allowed = |byte: u8| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
    };
    (1..=WORK_LABEL_MAX_LEN).contains(&label.len()) && label.bytes().all(allowed)
}

/// A version 4 UUID from the standard library's per-process random keys.
fn random_uuid() -> String {
    use std::hash::BuildHasher;
    let high = std::collections::hash_map::RandomState::new().hash_one(1u8);
    let low = std::collections::hash_map::RandomState::new().hash_one(2u8);
    let bits = (u128::from(high) << 64) | u128::from(low);
    let bits = (bits & !(0xF << 76)) | (0x4 << 76);
    let bits = (bits & !(0x3 << 62)) | (0x2 << 62);
    let hex = format!("{bits:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

pub(crate) fn delete_work_files_in(dir: &Path, paths: &[String]) -> AppResult<()> {
    let work = std::fs::canonicalize(dir)?;
    let checked = paths
        .iter()
        .map(|path| checked_work_file(&work, Path::new(path)))
        .collect::<AppResult<Vec<_>>>()?;
    for path in checked {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}

/// `path` when it names a regular file (or no file yet) directly in the
/// canonical work folder `work`; an error for anything else.
fn checked_work_file<'a>(work: &Path, path: &'a Path) -> AppResult<&'a Path> {
    let refused = || AppError::InvalidArgument {
        detail: format!("not a work file: {}", path.display()),
    };
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let canonical_parent = parent.and_then(|parent| std::fs::canonicalize(parent).ok());
    if canonical_parent.as_deref() != Some(work) {
        return Err(refused());
    }
    match std::fs::symlink_metadata(path) {
        Ok(meta) if !meta.file_type().is_file() => Err(refused()),
        _ => Ok(path),
    }
}

pub(crate) fn clear_work_dir_in(dir: &Path, now: SystemTime) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        // `DirEntry::metadata` does not follow a link, so a link is no file.
        let meta = entry.metadata()?;
        if meta.file_type().is_file() && is_stale(&meta, now) {
            std::fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

fn is_stale(meta: &std::fs::Metadata, now: SystemTime) -> bool {
    let age = meta
        .modified()
        .ok()
        .and_then(|modified| now.duration_since(modified).ok());
    age.is_some_and(|age| age > WORK_FILE_MAX_AGE)
}

#[cfg(test)]
#[path = "work_dir_tests.rs"]
mod work_dir_tests;
