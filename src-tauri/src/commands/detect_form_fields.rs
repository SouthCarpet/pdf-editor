use crate::app_state::AppState;
use crate::error::AppResult;
use crate::services::form_field_detection::{detect_scanned_form_fields, DetectedFormField};
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
#[specta::specta]
pub async fn detect_scanned_form_fields_cmd(
    state: State<'_, AppState>,
    path: String,
    page_index: u32,
    dpi: u32,
) -> AppResult<Vec<DetectedFormField>> {
    detect_fields(&state, path, page_index, dpi).await
}

/// The body of `detect_scanned_form_fields_cmd`, callable without Tauri
/// (tests).
pub(crate) async fn detect_fields(
    state: &AppState,
    path: String,
    page_index: u32,
    dpi: u32,
) -> AppResult<Vec<DetectedFormField>> {
    let folder = state.work_folder("detect-fields")?;
    let detected = detect_scanned_form_fields(
        &state.mupdf,
        &PathBuf::from(path),
        page_index,
        dpi,
        folder.path(),
    )
    .await
    .map(|analysis| analysis.fields);
    folder.finish_with(detected)
}
