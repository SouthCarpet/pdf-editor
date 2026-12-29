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
    let job = state.begin_job(&args.job_id);
    let input = PathBuf::from(&args.input);
    let out_dir = PathBuf::from(&args.out_dir);
    let ranges = split_ranges(&args.ranges);

    // Every part is written into the work folder first, so a failed split
    // changes no file in the user's folder. The parts take their places
    // together: a cancel leaves none of them.
    let folder = state.work_folder("split")?;
    let staged_dir = folder.path().to_path_buf();
    let step = job.steps(ranges.len());
    let parts = run_blocking(move || split_pdf(&input, &ranges, &staged_dir, step)).await;
    let saved = parts.and_then(|parts| {
        std::fs::create_dir_all(&out_dir)?;
        let name = |part: &PathBuf| part.file_name().unwrap_or_default().to_owned();
        let results = parts.into_iter().map(|part| {
            let target = out_dir.join(name(&part));
            (part, target)
        });
        let results: Vec<(PathBuf, PathBuf)> = results.collect();
        folder.commit_results(&results, &job.cancel)?;
        Ok(results)
    });
    let targets = folder.finish_with(saved)?.into_iter();
    Ok(SplitResult {
        output_paths: targets.map(|(_, to)| to.display().to_string()).collect(),
    })
}
