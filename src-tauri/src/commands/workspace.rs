// Phase 10 Task 57: open_document + save_document.
//
// Delta N (resolved on MSVC): `#[tauri::command] #[specta::specta]` are
// placed directly here in the lib. No main.rs wrapper needed.
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::persistence::recent_files::{add_recent, RecentFile};
use crate::services::pages::page_total;
use crate::services::workspace::{inspect_document, OpenedDocument};
use crate::util::file_stamp::FileStamp;
use crate::util::work_dir;
use chrono::Utc;
use std::path::PathBuf;
use std::time::SystemTime;
use tauri::State;

#[tauri::command]
#[specta::specta]
pub async fn open_document(state: State<'_, AppState>, path: String) -> AppResult<OpenedDocument> {
    let p = PathBuf::from(&path);
    let opened = tokio::task::spawn_blocking(move || inspect_document(&p))
        .await
        .map_err(AppError::join)??;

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
    .map_err(AppError::from)?;

    Ok(opened)
}

/// The number of pages of a file that a tool has. A tool page names a page that
/// the file does not have before the user starts the run.
#[tauri::command]
#[specta::specta]
pub async fn page_count_cmd(path: String) -> AppResult<u32> {
    page_total(&PathBuf::from(path)).await
}

/// `expected` is the stamp of the last save of the app into the target. When
/// another program changed the target since then, or it is gone, nothing is
/// written and the error is `target_changed`. `null` compares nothing: the user
/// chose the target in a dialog. Gives the stamp of the new file.
#[tauri::command]
#[specta::specta]
pub async fn save_document(
    _state: State<'_, AppState>,
    source_path: String,
    target_path: String,
    expected: Option<FileStamp>,
) -> AppResult<Option<FileStamp>> {
    let work = crate::util::paths::work_dir()?;
    replace_document(work, source_path, PathBuf::from(target_path), expected).await
}

/// The body of `save_document`. Plan 177 A1: temp file next to the target,
/// then a rename, so a failed save leaves the user's file as it was and the
/// error keeps its cause.
///
/// `source` is a work file of the front end (`work_file_path`), or the open
/// document itself. A work file is opened through a pin of the work folder
/// `work` as a plain file, so a link in its place is refused and the bytes
/// of a file outside the work folder never reach the target (fix round 2,
/// finding 5).
pub async fn replace_document(
    work: PathBuf,
    source: String,
    target: PathBuf,
    expected: Option<FileStamp>,
) -> AppResult<Option<FileStamp>> {
    tokio::task::spawn_blocking(move || {
        let mut staged = work_dir::open_save_source_in(&work, &source)?;
        crate::util::atomic_write::replace_known(&target, expected, |file| {
            std::io::copy(&mut staged, file).map(|_| ())
        })
        .map_err(AppError::from)
    })
    .await
    .map_err(AppError::join)?
}

/// Sent to the main window when a work folder of a tool run stays after the
/// run (plan 177 A1, fix round 2, finding 4). The front end shows the same
/// short note as for a work file of a save that stays.
pub const WORK_FILES_LEFT_EVENT: &str = "work-files-left";

// ---- Plan 177 A1: the app work folder (`util::work_dir`) ----
//
// The tools write their intermediate files there, never next to the user's
// file. The front end asks for a path, runs the tool into it and deletes
// the files when the run ends; `clear_work_dir` at app start deletes what a
// crash left behind.

/// A new, unique `<label>-<uuid>.pdf` path in the work folder. `label` is
/// `[a-z0-9_-]{1,32}`.
#[tauri::command]
#[specta::specta]
pub async fn work_file_path(label: String) -> AppResult<String> {
    let dir = crate::util::paths::work_dir()?;
    let path = work_dir::work_file_path_in(&dir, &label)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Deletes work files. Refuses the whole list, and deletes nothing, when one
/// path is not a file directly in the work folder (relative, with a `.` or
/// `..` component, a link or a folder). A path whose file does not exist is
/// skipped. A file that cannot be deleted is logged and kept for the next
/// start, which deletes it; the error of that file comes back.
#[tauri::command]
#[specta::specta]
pub async fn delete_work_files(paths: Vec<String>) -> AppResult<()> {
    let dir = crate::util::paths::work_dir()?;
    tokio::task::spawn_blocking(move || work_dir::delete_work_files_in(&dir, &paths))
        .await
        .map_err(AppError::join)?
}

/// At app start: deletes work files older than 24 hours, and the work files
/// that an earlier delete could not remove.
pub fn clear_work_dir() {
    let cleared = crate::util::paths::work_dir()
        .map_err(|error| format!("{error:#}"))
        .and_then(|dir| {
            work_dir::clear_work_dir_in(&dir, SystemTime::now()).map_err(|e| e.to_string())
        });
    if let Err(error) = cleared {
        tracing::warn!(target: "workspace", "could not clear the work folder: {error}");
    }
}
