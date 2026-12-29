// Phase 9 Task 49 — Merge tool. Pure-Rust lopdf path (no sidecar), wrapped
// in `spawn_blocking` because lopdf's load/save are sync CPU/IO. The job_id
// is registered with the cancellation registry mostly for parity with the
// other tool commands — lopdf merges are short and don't poll a token, so
// cancellation here is best-effort (forgets on success). Validation requires
// at least 2 inputs (UI enforces this too, but defence in depth).
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::error::Reason;
use crate::services::pdf_editor;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct MergeArgs {
    pub inputs: Vec<String>,
    pub output: String,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct MergeResult {
    pub output_paths: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn merge_pdfs_cmd(state: State<'_, AppState>, args: MergeArgs) -> AppResult<MergeResult> {
    merge(&state, args).await
}

/// The body of `merge_pdfs_cmd`, callable without Tauri (tests).
pub(crate) async fn merge(state: &AppState, args: MergeArgs) -> AppResult<MergeResult> {
    if args.inputs.len() < 2 {
        return Err(Reason::MergeOneFile.into());
    }
    let job = state.begin_job(&args.job_id);
    let inputs: Vec<PathBuf> = args.inputs.iter().map(PathBuf::from).collect();
    let step = job.steps(inputs.len());
    let make = move |file: &Path| pdf_editor::merge_pdfs(&inputs, file, step);
    let output = Path::new(&args.output);
    state
        .save_one_result("merge", output, &job.cancel, make)
        .await?;
    Ok(MergeResult {
        output_paths: vec![args.output],
    })
}
