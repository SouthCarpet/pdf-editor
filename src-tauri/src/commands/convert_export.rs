// Phase 9 Task 55 — Convert Export tool. Tier A (PDF → raster + text) is
// handled by MupdfWrapper (mutool sidecar — the in-process mupdf crate is
// deferred). Tier B (PDF → office formats) and PDF/A go through the
// LibreOffice sidecar; PDF/A follows Delta E (LO primary, GS fallback).
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::drawn_file::DrawnFile;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;
use tokio_util::sync::CancellationToken;
use tracing::warn;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Png,
    Jpg,
    Tiff,
    Txt,
    Html,
    Docx,
    Odt,
    Rtf,
    Epub,
    PdfA,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct ExportArgs {
    pub input: String,
    pub format: ExportFormat,
    pub out_dir: String,
    pub job_id: String,
    // Delta U Phase 17 Task 86a — per-format sub-options. All optional;
    // mutool / soffice currently use their built-in defaults, so these
    // survive over the FFI while a follow-up wires them through.
    #[serde(default)]
    pub raster_dpi: Option<u32>,
    #[serde(default)]
    pub raster_color_mode: Option<String>,
    #[serde(default)]
    pub jpeg_quality: Option<u8>,
    #[serde(default)]
    pub tiff_compression: Option<String>,
    #[serde(default)]
    pub page_range: Option<String>,
    #[serde(default)]
    pub txt_encoding: Option<String>,
    #[serde(default)]
    pub txt_layout: Option<String>,
    #[serde(default)]
    pub txt_page_separator: Option<String>,
    #[serde(default)]
    pub html_single_file: Option<bool>,
    #[serde(default)]
    pub html_embed_images_base64: Option<bool>,
    #[serde(default)]
    pub office_preserve_formatting: Option<bool>,
    #[serde(default)]
    pub office_embed_images: Option<bool>,
    #[serde(default)]
    pub office_page_break: Option<String>,
    #[serde(default)]
    pub pdfa_version: Option<u8>,
    #[serde(default)]
    pub pdfa_engine: Option<String>,
    #[serde(default)]
    pub pdfa_embed_all_fonts: Option<bool>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ExportResult {
    pub output_paths: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn convert_pdf_export_cmd(
    state: State<'_, AppState>,
    args: ExportArgs,
) -> AppResult<ExportResult> {
    convert_pdf_export(&state, args).await
}

/// The body of `convert_pdf_export_cmd`, callable without Tauri (tests).
pub(crate) async fn convert_pdf_export(
    state: &AppState,
    args: ExportArgs,
) -> AppResult<ExportResult> {
    let input = PathBuf::from(&args.input);
    let out_dir = PathBuf::from(&args.out_dir);
    std::fs::create_dir_all(&out_dir).map_err(AppError::from)?;
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("out")
        .to_string();

    // Plan 177 A1 fix round 1: every format is written into a work folder
    // first. Only a complete export replaces files in `out_dir`, each one
    // atomically, so a failed tool leaves the user's folder as it was.
    state.job_started(&args.job_id);
    let folder = state.work_folder("export")?;
    let token = state.cancellation.register(&args.job_id);
    let staged = export_into(state, &input, folder.path(), &stem, args.format, &token).await;
    state.cancellation.forget(&args.job_id);
    let committed = staged.and_then(|files| folder.commit_into(&files, &out_dir));
    let outputs = folder.finish_with(committed)?;
    Ok(ExportResult {
        output_paths: outputs.iter().map(|p| p.display().to_string()).collect(),
    })
}

/// Writes the export of `input` into `dir` (a work folder) and returns the
/// files to commit, in order.
async fn export_into(
    state: &AppState,
    input: &Path,
    dir: &Path,
    stem: &str,
    format: ExportFormat,
    token: &CancellationToken,
) -> AppResult<Vec<PathBuf>> {
    match format {
        ExportFormat::Png | ExportFormat::Jpg | ExportFormat::Tiff => {
            export_raster(state, input, dir, stem, format, token).await
        }
        ExportFormat::Txt => {
            let out = dir.join(format!("{stem}.txt"));
            let text = state.mupdf.extract_text(input).await?;
            crate::util::atomic_write::write_replace(&out, text.as_bytes())?;
            Ok(vec![out])
        }
        ExportFormat::Html => {
            // mutool convert -F html — single-file HTML output.
            let out = dir.join(format!("{stem}.html"));
            let drawn = DrawnFile::of(input, dir).await?;
            state
                .mupdf
                .convert_to_format(&drawn, &out, "html", 150, Some(token.clone()))
                .await?;
            Ok(vec![out])
        }
        ExportFormat::Docx | ExportFormat::Odt | ExportFormat::Rtf | ExportFormat::Epub => {
            let out = state
                .soffice
                .convert(input, dir, office_target(format), Some(token.clone()))
                .await?;
            Ok(vec![out])
        }
        ExportFormat::PdfA => export_pdfa(state, input, dir, stem, token).await,
    }
}

fn office_target(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Odt => "odt",
        ExportFormat::Rtf => "rtf",
        ExportFormat::Epub => "epub",
        _ => "docx",
    }
}

async fn export_raster(
    state: &AppState,
    input: &Path,
    dir: &Path,
    stem: &str,
    format: ExportFormat,
    token: &CancellationToken,
) -> AppResult<Vec<PathBuf>> {
    let (fmt, ext, multi_page_single_file) = match format {
        ExportFormat::Png => ("png", "png", false),
        ExportFormat::Jpg => ("jpeg", "jpg", false),
        ExportFormat::Tiff => ("tiff", "tiff", true),
        _ => unreachable!(),
    };
    // mutool's `-o` accepts a `%d` template for multi-file outputs.
    // For PNG/JPG we produce one file per page; for TIFF we write a
    // single multi-page TIFF.
    let pattern = if multi_page_single_file {
        dir.join(format!("{stem}.{ext}"))
    } else {
        dir.join(format!("{stem}-%d.{ext}"))
    };
    let drawn = DrawnFile::of(input, dir).await?;
    state
        .mupdf
        .convert_to_format(&drawn, &pattern, fmt, 150, Some(token.clone()))
        .await?;
    if multi_page_single_file {
        return Ok(vec![pattern]);
    }
    // mutool numbers the pages 1..N; the work folder holds only this run.
    Ok((1..=10_000u32)
        .map(|i| dir.join(format!("{stem}-{i}.{ext}")))
        .take_while(|candidate| candidate.exists())
        .collect())
}

async fn export_pdfa(
    state: &AppState,
    input: &Path,
    dir: &Path,
    stem: &str,
    token: &CancellationToken,
) -> AppResult<Vec<PathBuf>> {
    // Delta E: LO primary, GS fallback.
    let lo_target =
        "pdf:writer_pdf_Export:{\"SelectPdfVersion\":{\"type\":\"long\",\"value\":\"2\"}}";
    let lo_attempt = state
        .soffice
        .convert(input, dir, lo_target, Some(token.clone()))
        .await;
    match lo_attempt {
        Ok(out) => Ok(vec![out]),
        Err(lo_err) => {
            warn!(
                error = ?lo_err,
                "LibreOffice PDF/A export failed; falling back to Ghostscript"
            );
            let gs_out = dir.join(format!("{stem}.pdf"));
            state
                .gs
                .convert_to_pdfa(input, &gs_out, 2, Some(token.clone()))
                .await?;
            Ok(vec![gs_out])
        }
    }
}
