// Phase 9 Task 49 — Merge tool. Pure-Rust lopdf path (no sidecar), wrapped
// in `spawn_blocking` because lopdf's load/save are sync CPU/IO. The job_id
// is registered with the cancellation registry mostly for parity with the
// other tool commands — lopdf merges are short and don't poll a token, so
// cancellation here is best-effort (forgets on success). Validation requires
// at least 2 inputs (UI enforces this too, but defence in depth).
use crate::app_state::AppState;
use crate::error::{run_blocking, AppError, AppResult};
use crate::services::pdf_editor;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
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
    if args.inputs.len() < 2 {
        return Err(AppError::InvalidArgument {
            detail: "need at least 2 files".into(),
        });
    }
    let _token = state.cancellation.register(&args.job_id);
    let result = merge_into(&args).await;
    state.cancellation.forget(&args.job_id);
    result
}

/// The body of `merge_pdfs_cmd`. A failed save keeps its cause (fix round
/// 1, finding 6).
pub(crate) async fn merge_into(args: &MergeArgs) -> AppResult<MergeResult> {
    let inputs: Vec<PathBuf> = args.inputs.iter().map(PathBuf::from).collect();
    let output = PathBuf::from(&args.output);
    run_blocking(move || pdf_editor::merge_pdfs(&inputs, &output)).await?;
    Ok(MergeResult {
        output_paths: vec![args.output.clone()],
    })
}
