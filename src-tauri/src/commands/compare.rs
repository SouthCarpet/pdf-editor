// Compare: two documents, page by page, as pictures or as text. The page
// pictures come from mutool (`MupdfWrapper`), the pixel compare from
// `services/diff_engine.rs`, and the words from `services/text_compare.rs`.
use crate::app_state::AppState;
use crate::error::{on_blocking_thread, AppError, AppResult};
use crate::services::diff_engine::{pixel_diff, DiffOptions, VisualDiffPage, VisualDiffResult};
use crate::services::drawn_file::DrawnFile;
use crate::services::page_content::image_pages;
use crate::services::pdf_guard::load_guarded;
use crate::services::pdf_reader::{LopdfReader, PdfReader};
use crate::services::text_compare::{
    differences, words_of_pages, PageWords, TextDiffResult, TextSide,
};
use image::RgbaImage;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use tauri::State;
use tokio_util::sync::CancellationToken;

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
    let cancel = state.cancellation.register(&args.job_id);
    let diffed = diff_pages(state, &args, folder.path(), looks.path(), cancel).await;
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
    cancel: CancellationToken,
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
                .render_page_to_png(&left, i as u32, &l_png, opts.dpi, Some(cancel.clone()))
                .await?;
        }
        if i < r_pages {
            state
                .mupdf
                .render_page_to_png(&right, i as u32, &r_png, opts.dpi, Some(cancel.clone()))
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

/// The page counts of both documents (lopdf is sync, so a blocking thread
/// reads them).
pub(super) async fn page_counts(left: &Path, right: &Path) -> AppResult<(usize, usize)> {
    let (left, right) = (left.to_path_buf(), right.to_path_buf());
    tokio::task::spawn_blocking(move || -> AppResult<(usize, usize)> {
        let l = LopdfReader::open(&left)?;
        let r = LopdfReader::open(&right)?;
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
        diff_img.save(&diff_path).map_err(anyhow::Error::new)?;
        Ok(ratio)
    })
    .await
    .map_err(AppError::join)?
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct CompareTextArgs {
    pub left: String,
    pub right: String,
    pub job_id: String,
}

/// `cancel_job(job_id)` stops the run.
#[tauri::command]
#[specta::specta]
pub async fn compare_text_cmd(
    state: State<'_, AppState>,
    args: CompareTextArgs,
) -> AppResult<TextDiffResult> {
    compare_text(&state, args).await
}

/// The body of `compare_text_cmd`, callable without Tauri (tests).
pub(crate) async fn compare_text(
    state: &AppState,
    args: CompareTextArgs,
) -> AppResult<TextDiffResult> {
    let folder = state.work_folder("compare-text")?;
    let cancel = state.cancellation.register(&args.job_id);
    let compared = text_of_both(state, &args, folder.path(), cancel).await;
    state.cancellation.forget(&args.job_id);
    folder.finish_with(compared)
}

async fn text_of_both(
    state: &AppState,
    args: &CompareTextArgs,
    looks: &Path,
    cancel: CancellationToken,
) -> AppResult<TextDiffResult> {
    let left = ComparedText::of(state, &args.left, looks, cancel.clone()).await?;
    let right = ComparedText::of(state, &args.right, looks, cancel).await?;
    on_blocking_thread(move || Ok(text_result(left, right))).await
}

/// The words and the picture pages of one document.
struct ComparedText {
    words: Vec<PageWords>,
    side: TextSide,
}

impl ComparedText {
    async fn of(
        state: &AppState,
        path: &str,
        looks: &Path,
        cancel: CancellationToken,
    ) -> AppResult<ComparedText> {
        let path = PathBuf::from(path);
        let drawn = DrawnFile::of(&path, looks).await?;
        let lines = state.mupdf.page_lines(&drawn, cancel).await?;
        on_blocking_thread(move || {
            let words = words_of_pages(&lines).map_err(anyhow::Error::new)?;
            let doc = load_guarded(&path).map_err(AppError::pdf_load)?;
            let has_no_words = |page: &u32| {
                let words = words.get(*page as usize);
                words.is_none_or(Vec::is_empty)
            };
            let pictures = image_pages(&doc).into_iter().filter(has_no_words);
            let side = TextSide {
                has_text: words.iter().any(|page| !page.is_empty()),
                picture_pages: pictures.map(|page| page + 1).collect(),
            };
            Ok(ComparedText { words, side })
        })
        .await
    }
}

/// A document with no text has nothing to compare, so it gives no difference.
fn text_result(left: ComparedText, right: ComparedText) -> TextDiffResult {
    let pages = match left.side.has_text && right.side.has_text {
        true => differences(&left.words, &right.words),
        false => Vec::new(),
    };
    TextDiffResult {
        pages,
        left: left.side,
        right: right.side,
    }
}
