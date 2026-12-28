// Phase 11 Task 65 — Compare tool commands.
//
// Phase-11 architectural note (Delta Q): the original `diff_engine` service
// embedded the rendering call (which goes through the deferred
// `pdf_renderer::render_page_to_png` stub). After Phase 11 we split that
// step out: this command orchestrates rendering via the mupdf sidecar
// directly, then hands the rendered PNGs to `pixel_diff` in the diff
// engine. Once an in-process renderer ships, `visual_diff_pdfs` can be
// reverted to single-call usage without affecting this command.
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::diff_engine::{
    pixel_diff, text_diff_pdfs, DiffOptions, TextDiffResult, VisualDiffPage, VisualDiffResult,
};
use crate::services::drawn_file::DrawnFile;
use crate::services::pdf_guard::refuse_locked;
use crate::services::pdf_reader::{LopdfReader, PdfReader};
use image::RgbaImage;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use tauri::State;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct CompareArgs {
    pub left: String,
    pub right: String,
    pub job_id: String,
    pub dpi: u32,
    pub tolerance: f32,
}

#[tauri::command]
#[specta::specta]
pub async fn compare_visual_cmd(
    state: State<'_, AppState>,
    args: CompareArgs,
) -> AppResult<VisualDiffResult> {
    compare_visual(&state, args).await
}

/// The body of `compare_visual_cmd`, callable without Tauri (tests).
pub(crate) async fn compare_visual(
    state: &AppState,
    args: CompareArgs,
) -> AppResult<VisualDiffResult> {
    // Plan 177 A1, fix round 2, finding 6: the page renders of the mupdf
    // sidecar and the diff images go into a folder of the run in the app
    // work folder, never into the OS temp folder.
    let folder = state.work_folder("compare")?;
    // The copies with the looks of the fields go at the end of the run; the
    // other folder stays for the viewer.
    let looks = state.work_folder("compare-looks")?;
    let _token = state.cancellation.register(&args.job_id);
    let diffed = diff_pages(state, &args, folder.path(), looks.path()).await;
    state.cancellation.forget(&args.job_id);
    let diffed = looks.finish_with(diffed);
    match diffed {
        Ok(pages) => {
            // The front end reads the diff images after this command. The
            // folder stays; the start cleanup removes it when it is older
            // than 24 hours.
            folder.keep();
            Ok(VisualDiffResult { pages })
        }
        Err(error) => folder.finish_with(Err(error)),
    }
}

/// Renders each page of both documents into `out_dir` and writes one diff
/// image for each page. `looks` is the folder for the files that are drawn.
async fn diff_pages(
    state: &AppState,
    args: &CompareArgs,
    out_dir: &Path,
    looks: &Path,
) -> AppResult<Vec<VisualDiffPage>> {
    let left = PathBuf::from(&args.left);
    let right = PathBuf::from(&args.right);
    let (l_pages, r_pages) = page_counts(&left, &right).await?;
    let left = DrawnFile::of(&left, looks).await?;
    let right = DrawnFile::of(&right, looks).await?;

    let pages = l_pages.max(r_pages);
    let opts = DiffOptions {
        dpi: args.dpi,
        tolerance: args.tolerance,
    };

    let job = state.job_started(&args.job_id);
    let mut results = Vec::with_capacity(pages);
    for i in 0..pages {
        let l_png = out_dir.join(format!("l_{i}.png"));
        let r_png = out_dir.join(format!("r_{i}.png"));

        // Render each side via the mupdf sidecar. Skip pages that don't
        // exist on a particular side — the PNG simply won't be produced
        // and the diff will be all-changed for that span.
        if i < l_pages {
            state
                .mupdf
                .render_page_to_png(&left, i as u32, &l_png, opts.dpi, None)
                .await?;
        }
        if i < r_pages {
            state
                .mupdf
                .render_page_to_png(&right, i as u32, &r_png, opts.dpi, None)
                .await?;
        }

        let diff_path = out_dir.join(format!("diff_{i}.png"));
        let ratio = write_diff_image(l_png, r_png, diff_path.clone(), opts.tolerance).await?;

        results.push(VisualDiffPage {
            page_index: i,
            diff_image: diff_path.display().to_string(),
            changed_pixel_ratio: ratio,
        });
        job.share(results.len(), pages);
    }

    Ok(results)
}

/// A document that Compare cannot read: the cause of a lock or a refused
/// access when the error has one, else a damaged PDF.
fn unreadable(error: anyhow::Error) -> AppError {
    AppError::io_cause(error.as_ref()).unwrap_or_else(|| AppError::PdfCorrupted {
        detail: error.to_string(),
    })
}

/// The page counts of both documents (lopdf is sync, so a blocking thread
/// reads them).
pub(super) async fn page_counts(left: &Path, right: &Path) -> AppResult<(usize, usize)> {
    let (left, right) = (left.to_path_buf(), right.to_path_buf());
    tokio::task::spawn_blocking(move || -> AppResult<(usize, usize)> {
        let l = LopdfReader::open(&left).map_err(unreadable)?;
        let r = LopdfReader::open(&right).map_err(unreadable)?;
        Ok((l.page_count(), r.page_count()))
    })
    .await
    .map_err(AppError::join)?
}

/// Writes the diff image of one page into `diff_path` and returns the ratio
/// of changed pixels. A side with no render counts as all changed.
async fn write_diff_image(
    l_path: PathBuf,
    r_path: PathBuf,
    diff_path: PathBuf,
    tolerance: f32,
) -> AppResult<f32> {
    tokio::task::spawn_blocking(move || -> AppResult<f32> {
        let l_img = image::open(&l_path).ok().map(|x| x.to_rgba8());
        let r_img = image::open(&r_path).ok().map(|x| x.to_rgba8());
        let (diff_img, ratio) = match (l_img, r_img) {
            (Some(a), Some(b)) => pixel_diff(&a, &b, tolerance),
            _ => (RgbaImage::new(10, 10), 1.0),
        };
        diff_img.save(&diff_path).map_err(|e| {
            AppError::io_cause(&e).unwrap_or_else(|| AppError::Internal {
                detail: format!("save diff: {e}"),
            })
        })?;
        Ok(ratio)
    })
    .await
    .map_err(AppError::join)?
}

#[tauri::command]
#[specta::specta]
pub async fn compare_text_cmd(
    state: State<'_, AppState>,
    args: CompareArgs,
) -> AppResult<TextDiffResult> {
    compare_text(&state, args).await
}

/// The body of `compare_text_cmd`, callable without Tauri (tests).
pub(crate) async fn compare_text(state: &AppState, args: CompareArgs) -> AppResult<TextDiffResult> {
    let left = PathBuf::from(&args.left);
    let right = PathBuf::from(&args.right);
    refuse_locked(&left).await?;
    refuse_locked(&right).await?;
    let _token = state.cancellation.register(&args.job_id);
    let result = tokio::task::spawn_blocking(move || text_diff_pdfs(&left, &right))
        .await
        .map_err(AppError::join)?
        .map_err(AppError::from)?;
    state.cancellation.forget(&args.job_id);
    Ok(result)
}
