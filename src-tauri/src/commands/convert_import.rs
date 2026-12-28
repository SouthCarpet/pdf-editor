// Phase 9 Task 56 — Convert Import tool (images / office → PDF).
//
// Heuristic: if all inputs are recognised raster formats, assemble them
// into a single PDF in-process via `image_to_pdf::images_to_pdf` (Phase 5
// Task 31). Otherwise dispatch to LibreOffice via `SofficeWrapper`,
// which requires exactly one input (DOCX/ODT/XLSX/PPTX/RTF/HTML/TXT/EPUB).
use crate::app_state::AppState;
use crate::error::{run_blocking, AppError, AppResult};
use crate::services::image_to_pdf;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct ImportArgs {
    pub inputs: Vec<String>,
    pub output: String,
    pub job_id: String,
    // Delta U Phase 17 Task 86a — page size / orientation / margins /
    // image fit / arrangement. Optional; advisory until image_to_pdf
    // and the LO export path honor each knob.
    #[serde(default)]
    pub page_size: Option<String>,
    #[serde(default)]
    pub custom_width_mm: Option<f32>,
    #[serde(default)]
    pub custom_height_mm: Option<f32>,
    #[serde(default)]
    pub orientation: Option<String>,
    #[serde(default)]
    pub margins: Option<String>,
    #[serde(default)]
    pub custom_margin_mm: Option<f32>,
    #[serde(default)]
    pub image_fit: Option<String>,
    #[serde(default)]
    pub arrangement: Option<String>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ImportResult {
    pub output_paths: Vec<String>,
}

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "tif", "tiff", "bmp"];

#[tauri::command]
#[specta::specta]
pub async fn convert_to_pdf_cmd(
    state: State<'_, AppState>,
    args: ImportArgs,
) -> AppResult<ImportResult> {
    convert_to_pdf(&state, args).await
}

/// The body of `convert_to_pdf_cmd`, callable without Tauri (tests).
pub(crate) async fn convert_to_pdf(state: &AppState, args: ImportArgs) -> AppResult<ImportResult> {
    if args.inputs.is_empty() {
        return Err(AppError::InvalidArgument {
            detail: "no inputs".into(),
        });
    }
    let inputs: Vec<PathBuf> = args.inputs.iter().map(PathBuf::from).collect();

    let all_images = inputs.iter().all(|p| {
        p.extension()
            .and_then(|e| e.to_str())
            .map(|s| IMAGE_EXTS.contains(&s.to_lowercase().as_str()))
            .unwrap_or(false)
    });

    let output = PathBuf::from(&args.output);
    let token = state.cancellation.register(&args.job_id);
    let job = state.job_started(&args.job_id);
    let converted = if all_images {
        // `images_to_pdf` saves through `atomic_write::save_pdf`.
        run_blocking(move || {
            let done = |read| job.share(read, inputs.len());
            image_to_pdf::images_to_pdf(&inputs, &output, 72.0, done)
        })
        .await
    } else {
        office_to_pdf(state, &inputs, &output, token).await
    };
    state.cancellation.forget(&args.job_id);
    converted?;
    Ok(ImportResult {
        output_paths: vec![args.output],
    })
}

/// LibreOffice writes `<input stem>.pdf` into its output folder (and its
/// profile below it). Plan 177 A1 fix round 1: that folder is a work
/// folder, never the user's folder; the result then replaces `output`
/// atomically.
async fn office_to_pdf(
    state: &AppState,
    inputs: &[PathBuf],
    output: &Path,
    token: tokio_util::sync::CancellationToken,
) -> AppResult<()> {
    let [input] = inputs else {
        return Err(AppError::InvalidArgument {
            detail: "office formats require a single input".into(),
        });
    };
    let folder = state.work_folder("import")?;
    let converted = state
        .soffice
        .convert_to_pdf(input, folder.path(), Some(token))
        .await;
    let committed = converted.and_then(|pdf| folder.commit(&pdf, output));
    folder.finish_with(committed)
}
