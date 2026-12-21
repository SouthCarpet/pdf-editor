// Phase 9 Task 52 — Compress tool. Drives Ghostscript via the
// `GhostscriptWrapper` (Phase 4). Three presets (Recommended / High /
// Maximum) map to `-dPDFSETTINGS=/ebook|/screen` plus tuned DPI + JPEG
// quality (see `sidecars::ghostscript::CompressionPreset`). Reports the
// before/after byte counts so the React layer can show "Saved X%".
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::sidecars::ghostscript::CompressionPreset;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::State;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CompressionPresetDto {
    Recommended,
    High,
    Maximum,
}

impl From<CompressionPresetDto> for CompressionPreset {
    fn from(d: CompressionPresetDto) -> Self {
        match d {
            CompressionPresetDto::Recommended => CompressionPreset::Recommended,
            CompressionPresetDto::High => CompressionPreset::High,
            CompressionPresetDto::Maximum => CompressionPreset::Maximum,
        }
    }
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct CompressArgs {
    pub input: String,
    pub output: String,
    pub preset: CompressionPresetDto,
    pub job_id: String,
    // Delta U Phase 17 Task 86a — Custom-path knobs. All optional; the
    // GhostscriptWrapper currently exposes only preset-driven defaults,
    // so these survive over FFI but do not yet alter behavior.
    #[serde(default)]
    pub custom_quality: Option<u8>,
    #[serde(default)]
    pub custom_dpi: Option<u16>,
    #[serde(default)]
    pub color_dpi: Option<u16>,
    #[serde(default)]
    pub gray_dpi: Option<u16>,
    #[serde(default)]
    pub mono_dpi: Option<u16>,
    #[serde(default)]
    pub color_mode: Option<String>,
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default)]
    pub downsample: Option<String>,
    #[serde(default)]
    pub remove_exif: Option<bool>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct CompressResult {
    pub output_paths: Vec<String>,
    pub before_bytes: u64,
    pub after_bytes: u64,
}

#[tauri::command]
#[specta::specta]
pub async fn compress_pdf_cmd(
    state: State<'_, AppState>,
    args: CompressArgs,
) -> AppResult<CompressResult> {
    compress_pdf(&state, args).await
}

/// The body of `compress_pdf_cmd`, callable without Tauri (tests).
pub(crate) async fn compress_pdf(
    state: &AppState,
    args: CompressArgs,
) -> AppResult<CompressResult> {
    let input = PathBuf::from(&args.input);
    let output = PathBuf::from(&args.output);
    let before_bytes = std::fs::metadata(&input)
        .map_err(|e| AppError::IoError {
            detail: e.to_string(),
        })?
        .len();

    // Plan 177 A1 fix round 1: Ghostscript writes into the work folder; a
    // failed run never touches the user's file (it opens its output before
    // it reads the input). The result replaces the target atomically. Fix
    // round 2, finding 4: the run ends with `finish_with`, so a work folder
    // that stays never changes the outcome and the user gets the note.
    let folder = state.work_folder("compress")?;
    let staged = folder.file("compressed.pdf");
    let token = state.cancellation.register(&args.job_id);
    let compressed = state
        .gs
        .compress(&input, &staged, args.preset.into(), Some(token))
        .await;
    state.cancellation.forget(&args.job_id);
    let committed = compressed.and_then(|_| folder.commit(&staged, &output));
    folder.finish_with(committed)?;

    let after_bytes = std::fs::metadata(&output)
        .map_err(|e| AppError::IoError {
            detail: e.to_string(),
        })?
        .len();
    Ok(CompressResult {
        output_paths: vec![args.output],
        before_bytes,
        after_bytes,
    })
}
