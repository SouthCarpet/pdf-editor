// Phase 11 Task 62 — Crop tool command.
//
// A rectangle of the user, or the box of the content of one page. For the
// second, mutool draws the page into a folder of the run in the app work
// folder, and `services/crop.rs` finds the box in the picture. The box goes
// into `/CropBox`. The Pipeline step has the same `CropOptions` and calls the
// same `crop_file`.
use crate::app_state::AppState;
use crate::error::Reason;
use crate::error::{run_blocking, AppError, AppResult};
use crate::services::crop::auto_detect_bbox_from_image;
use crate::services::drawn_file::DrawnFile;
use lopdf::Object;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::State;
use tokio_util::sync::CancellationToken;

const AUTO_DETECT_DPI: u32 = 100;

#[derive(Debug, Clone, Deserialize, Serialize, specta::Type)]
pub struct CropOptions {
    /// x, y, width and height in PDF points.
    pub bbox: Option<[f32; 4]>,
    pub auto_detect: bool,
    /// The box of an automatic crop holds each point that is darker than this.
    pub auto_detect_threshold: u8,
    /// From 0: the page of an automatic crop, and the page to crop when not
    /// all are.
    pub page_index: u32,
    pub apply_to_all_pages: bool,
}

#[cfg(test)]
impl CropOptions {
    /// Each page to `bbox`.
    pub(crate) fn to(bbox: [f32; 4]) -> Self {
        Self {
            bbox: Some(bbox),
            auto_detect: false,
            auto_detect_threshold: 240,
            page_index: 0,
            apply_to_all_pages: true,
        }
    }

    /// Page 1 to its content.
    pub(crate) fn automatic() -> Self {
        Self {
            bbox: None,
            auto_detect: true,
            auto_detect_threshold: 240,
            page_index: 0,
            apply_to_all_pages: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct CropArgs {
    pub input: String,
    pub output: String,
    pub options: CropOptions,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct CropResult {
    pub output_paths: Vec<String>,
    pub bbox_applied: [f32; 4],
}

#[tauri::command]
#[specta::specta]
pub async fn crop_pdf_cmd(state: State<'_, AppState>, args: CropArgs) -> AppResult<CropResult> {
    crop_pdf(&state, args).await
}

/// The body of `crop_pdf_cmd`, callable without Tauri (tests).
pub(crate) async fn crop_pdf(state: &AppState, args: CropArgs) -> AppResult<CropResult> {
    let folder = state.work_folder("crop")?;
    let token = state.cancellation.register(&args.job_id);
    let (input, output) = (Path::new(&args.input), Path::new(&args.output));
    let cropped = crop_file(state, input, output, &args.options, folder.path(), token).await;
    state.cancellation.forget(&args.job_id);
    Ok(CropResult {
        bbox_applied: folder.finish_with(cropped)?,
        output_paths: vec![args.output],
    })
}

/// Crops `input` into `output` and gives the box back. `dir` is a folder in a
/// work folder, for the picture of the page.
pub(crate) async fn crop_file(
    state: &AppState,
    input: &Path,
    output: &Path,
    options: &CropOptions,
    dir: &Path,
    token: CancellationToken,
) -> AppResult<[f32; 4]> {
    let bbox = match options.auto_detect {
        true => detect_bbox(state, input, options, dir, token).await?,
        false => options.bbox.ok_or(Reason::NoCropArea)?,
    };
    let (input, output, options) = (input.to_path_buf(), output.to_path_buf(), options.clone());
    run_blocking(move || Ok(write_crop_box(&input, &output, bbox, &options)?)).await?;
    Ok(bbox)
}

/// Draws the page into `dir` and finds the box of its content.
async fn detect_bbox(
    state: &AppState,
    input: &Path,
    options: &CropOptions,
    dir: &Path,
    token: CancellationToken,
) -> AppResult<[f32; 4]> {
    let drawn = DrawnFile::of(input, dir).await?;
    let png = dir.join("crop-sample.png");
    let page = options.page_index;
    state
        .mupdf
        .render_page_to_png(&drawn, page, &png, AUTO_DETECT_DPI, Some(token))
        .await?;
    let threshold = options.auto_detect_threshold;
    let detected =
        run_blocking(move || auto_detect_bbox_from_image(&png, AUTO_DETECT_DPI, threshold));
    let (x, y, width, height) = detected.await?;
    Ok([x, y, width, height])
}

/// Sets `/CropBox` on the pages of the options, then saves with
/// `atomic_write::save_pdf`, so a failed save keeps its cause.
fn write_crop_box(
    input: &Path,
    output: &Path,
    bbox: [f32; 4],
    options: &CropOptions,
) -> AppResult<()> {
    let mut doc = crate::services::pdf_guard::load_guarded(input).map_err(AppError::pdf_load)?;
    let pages = doc.get_pages();
    let target_pages: Vec<u32> = if options.apply_to_all_pages {
        pages.keys().copied().collect()
    } else {
        vec![options.page_index + 1]
    };
    let crop_array = vec![
        Object::Real(bbox[0]),
        Object::Real(bbox[1]),
        Object::Real(bbox[0] + bbox[2]),
        Object::Real(bbox[1] + bbox[3]),
    ];
    for page_id in target_pages.iter().filter_map(|number| pages.get(number)) {
        if let Some(Ok(page)) = doc.objects.get_mut(page_id).map(Object::as_dict_mut) {
            page.set("CropBox", crop_array.clone());
        }
    }
    doc.compress();
    crate::util::atomic_write::save_pdf(&mut doc, output)?;
    Ok(())
}
