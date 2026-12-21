// Phase 11 Task 62 — Crop tool command.
//
// Manual rectangle or auto-detect. Auto-detect first renders the target
// page via the mupdf sidecar (`state.mupdf.render_page_to_png`) into a
// folder of the run in the app work folder, then scans the PNG for the
// bounding box of darkest content. The detected bbox is applied as `/CropBox` to either the
// single active page or every page in the document (`apply_to_all_pages`).
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::crop::auto_detect_bbox_from_image;
use lopdf::Object;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;

const AUTO_DETECT_DPI: u32 = 100;
const DEFAULT_AUTO_DETECT_THRESHOLD: u8 = 240;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct CropArgs {
    pub input: String,
    pub output: String,
    pub page_index: u32,
    pub bbox: Option<[f32; 4]>, // x, y, w, h in PDF points
    pub auto_detect: bool,
    pub apply_to_all_pages: bool,
    pub job_id: String,
    // Delta U Phase 17 Task 86a — extra fields. apply_to overrides
    // apply_to_all_pages when set; auto_detect_threshold replaces the
    // module-private constant when supplied.
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub aspect_ratio_w: Option<f32>,
    #[serde(default)]
    pub aspect_ratio_h: Option<f32>,
    #[serde(default)]
    pub page_size_preset: Option<String>,
    #[serde(default)]
    pub margin_preset: Option<String>,
    #[serde(default)]
    pub margin_custom_mm: Option<f32>,
    #[serde(default)]
    pub apply_to: Option<String>,
    #[serde(default)]
    pub apply_range: Option<String>,
    #[serde(default)]
    pub auto_detect_threshold: Option<u8>,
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
    let _token = state.cancellation.register(&args.job_id);
    let result = crop_into(state, &args).await;
    state.cancellation.forget(&args.job_id);
    result
}

async fn crop_into(state: &AppState, args: &CropArgs) -> AppResult<CropResult> {
    let input = PathBuf::from(&args.input);
    let output = PathBuf::from(&args.output);
    let bbox = resolve_bbox(state, args, &input).await?;
    let all_pages = args.apply_to_all_pages;
    let page_index = args.page_index;
    tokio::task::spawn_blocking(move || {
        write_crop_box(&input, &output, bbox, all_pages, page_index)
    })
    .await
    .map_err(|e| AppError::Internal {
        detail: e.to_string(),
    })??;
    Ok(CropResult {
        output_paths: vec![args.output.clone()],
        bbox_applied: bbox,
    })
}

/// The bbox the user gave, or the one found on a render of the page. The
/// mupdf sidecar renders it into a folder of the run in the app work folder
/// (plan 177 A1, fix round 2, finding 6).
async fn resolve_bbox(state: &AppState, args: &CropArgs, input: &Path) -> AppResult<[f32; 4]> {
    if !args.auto_detect {
        return args.bbox.ok_or_else(|| AppError::InvalidArgument {
            detail: "bbox required when auto_detect = false".into(),
        });
    }
    let folder = state.work_folder("crop")?;
    let detected = detect_bbox(state, args, input, &folder.file("p.png")).await;
    folder.finish_with(detected)
}

/// Renders the page into `png` and finds the box of its content.
async fn detect_bbox(
    state: &AppState,
    args: &CropArgs,
    input: &Path,
    png: &Path,
) -> AppResult<[f32; 4]> {
    let threshold: u8 = args
        .auto_detect_threshold
        .unwrap_or(DEFAULT_AUTO_DETECT_THRESHOLD);
    let png = png.to_path_buf();
    state
        .mupdf
        .render_page_to_png(input, args.page_index, &png, AUTO_DETECT_DPI, None)
        .await?;
    let detected = tokio::task::spawn_blocking(move || {
        auto_detect_bbox_from_image(&png, AUTO_DETECT_DPI, threshold)
    })
    .await
    .map_err(|e| AppError::Internal {
        detail: e.to_string(),
    })?
    .map_err(|e| AppError::Internal {
        detail: format!("{e:#}"),
    })?;
    Ok([detected.0, detected.1, detected.2, detected.3])
}

/// Sets `/CropBox` on every page or on page `page_index`, then saves with
/// `atomic_write::save_pdf`, so a failed save keeps its cause.
fn write_crop_box(
    input: &Path,
    output: &Path,
    bbox: [f32; 4],
    all_pages: bool,
    page_index: u32,
) -> AppResult<()> {
    let mut doc =
        crate::services::pdf_guard::load_guarded(input).map_err(|e| AppError::PdfCorrupted {
            detail: e.to_string(),
        })?;
    let pages = doc.get_pages();
    let target_pages: Vec<u32> = if all_pages {
        pages.keys().copied().collect()
    } else {
        vec![page_index + 1]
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
