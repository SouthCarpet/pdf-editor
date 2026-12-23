//! The OCR languages in Settings > Components
//! (`services/ocr_languages.rs`).
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::persistence::settings;
use crate::services::ocr_languages::{
    language_list, OcrDownload, OcrDownloadStatus, OcrLanguageOverview, OcrLanguageStore,
};
use crate::services::release_check;
use crate::util::paths::settings_path;
use std::path::PathBuf;
use tauri::ipc::Channel;
use tauri::State;

/// The languages of the download list and every other installed one.
#[tauri::command]
#[specta::specta]
pub async fn list_ocr_languages(state: State<'_, AppState>) -> AppResult<OcrLanguageOverview> {
    let downloaded = match settings_path().ok() {
        Some(path) => settings::downloaded_ocr_languages(&path).await,
        None => Vec::new(),
    };
    let store = state.ocr_languages.clone();
    tokio::task::spawn_blocking(move || store.overview(&language_list(), &downloaded))
        .await
        .map_err(AppError::join)
}

/// Copies a `.traineddata` file of the user into the app data folder and
/// gives the language code.
#[tauri::command]
#[specta::specta]
pub async fn add_ocr_language(
    state: State<'_, AppState>,
    source_path: String,
) -> AppResult<String> {
    let store = state.ocr_languages.clone();
    let code = tokio::task::spawn_blocking(move || store.add(&PathBuf::from(source_path)))
        .await
        .map_err(AppError::join)??;
    remember_source(&code, false).await;
    Ok(code)
}

/// Downloads the language `code` of the list. Only after a click on
/// **Install**; the switch of the update check has no effect here.
/// `on_progress` gets whole percents; `cancel_job(job_id)` stops it.
#[tauri::command]
#[specta::specta]
pub async fn download_ocr_language(
    state: State<'_, AppState>,
    code: String,
    job_id: String,
    on_progress: Channel<u32>,
) -> AppResult<OcrDownload> {
    let list = language_list().map_err(|detail| AppError::Internal { detail })?;
    let Some(language) = list.languages.iter().find(|entry| entry.code == code) else {
        return Ok(OcrDownload::of(OcrDownloadStatus::NotFound));
    };
    let cancel = state.cancellation.register(&job_id);
    let result = state
        .ocr_languages
        .download(
            &list.release,
            language,
            &release_check::HttpDownload,
            &cancel,
            |percent| {
                let _ = on_progress.send(percent);
            },
        )
        .await;
    state.cancellation.forget(&job_id);
    if result.status == OcrDownloadStatus::Installed {
        remember_source(&code, true).await;
    }
    Ok(result)
}

/// Settings names the source of a file. The language works without this
/// entry, so a failure only goes to the log.
async fn remember_source(code: &str, downloaded: bool) {
    let stored = match settings_path() {
        Ok(path) => settings::set_ocr_language_downloaded(&path, code, downloaded).await,
        Err(error) => Err(error),
    };
    if let Err(error) = stored {
        tracing::warn!(target: "ocr", "could not store the source of {code}: {error:#}");
    }
}

/// At app start, in the background: deletes the `.part` files of a download
/// that did not end.
pub fn clear_language_parts() {
    OcrLanguageStore::of_app().clear_parts();
}
