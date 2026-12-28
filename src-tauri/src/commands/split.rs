// Phase 9 Task 50 — Split tool. Per-range slicing using lopdf's
// `delete_pages`. Output filenames follow `{stem}_NN.pdf` produced by
// `pdf_editor::split_pdf` (Phase 5 Task 28).
use crate::app_state::AppState;
use crate::error::{run_blocking, AppResult};
use crate::services::pdf_editor::{split_pdf, split_ranges};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::State;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct SplitArgs {
    pub input: String,
    pub ranges: Vec<[u32; 2]>,
    pub out_dir: String,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct SplitResult {
    pub output_paths: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn split_pdf_cmd(state: State<'_, AppState>, args: SplitArgs) -> AppResult<SplitResult> {
    split_into_files(&state, args).await
}

/// The body of `split_pdf_cmd`, callable without Tauri (tests).
pub(crate) async fn split_into_files(state: &AppState, args: SplitArgs) -> AppResult<SplitResult> {
    let _token = state.cancellation.register(&args.job_id);
    let input = PathBuf::from(&args.input);
    let out_dir = PathBuf::from(&args.out_dir);
    let ranges = split_ranges(&args.ranges);

    // Plan 177 A1 fix round 1: every part is written into the work folder
    // first, so a failed split changes no file in the user's folder. Then
    // each part replaces its target atomically, in order.
    let folder = state.work_folder("split")?;
    let staged_dir = folder.path().to_path_buf();
    let job = state.job_started(&args.job_id);
    let staged = run_blocking(move || {
        let done = |written| job.share(written, ranges.len());
        split_pdf(&input, &ranges, &staged_dir, done)
    })
    .await;
    let committed = staged.and_then(|files| {
        std::fs::create_dir_all(&out_dir)?;
        folder.commit_into(&files, &out_dir)
    });
    let outputs = folder.finish_with(committed)?;

    state.cancellation.forget(&args.job_id);
    Ok(SplitResult {
        output_paths: outputs.iter().map(|p| p.display().to_string()).collect(),
    })
}
