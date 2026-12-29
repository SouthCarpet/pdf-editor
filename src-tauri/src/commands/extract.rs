// Phase 9 Task 51 — Extract Pages tool. Selects a sparse page set and
// writes them to a single output PDF via `pdf_editor::extract_pages`.
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::services::pdf_editor::extract_pages;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct ExtractArgs {
    pub input: String,
    pub pages: Vec<u32>,
    pub output: String,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ExtractResult {
    pub output_paths: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn extract_pages_cmd(
    state: State<'_, AppState>,
    args: ExtractArgs,
) -> AppResult<ExtractResult> {
    extract(&state, args).await
}

/// The body of `extract_pages_cmd`, callable without Tauri (tests).
pub(crate) async fn extract(state: &AppState, args: ExtractArgs) -> AppResult<ExtractResult> {
    let job = state.begin_job(&args.job_id);
    let (input, pages) = (PathBuf::from(&args.input), args.pages);
    let make = move |file: &Path| extract_pages(&input, &pages, file);
    let output = Path::new(&args.output);
    state
        .save_one_result("extract", output, &job.cancel, make)
        .await?;
    Ok(ExtractResult {
        output_paths: vec![args.output],
    })
}
