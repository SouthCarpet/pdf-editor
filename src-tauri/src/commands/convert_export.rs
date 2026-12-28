// Phase 9 Task 55 — Convert Export tool. The pictures, TXT and HTML come from
// mutool, the office formats from LibreOffice, and PDF/A from Ghostscript.
// The Pipeline step has the same `ExportOptions` and calls the same
// `export_file`.
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::pipeline::output_name::OutputName;
use crate::pipeline::run_file::RunFile;
use crate::services::drawn_file::DrawnFile;
use crate::util::same_file::is_same_file;
use crate::util::work_dir::WorkFolder;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;
use tokio_util::sync::CancellationToken;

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

#[derive(Debug, Clone, Deserialize, Serialize, specta::Type)]
pub struct ExportOptions {
    pub format: ExportFormat,
}

#[cfg(test)]
impl ExportOptions {
    /// The options that the tool shows first.
    pub(crate) fn of(format: ExportFormat) -> Self {
        Self { format }
    }
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct ExportArgs {
    pub input: String,
    pub options: ExportOptions,
    pub out_dir: String,
    pub job_id: String,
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
    let input = RunFile::input(PathBuf::from(&args.input));
    let out_dir = PathBuf::from(&args.out_dir);
    std::fs::create_dir_all(&out_dir).map_err(AppError::from)?;

    // Plan 177 A1 fix round 1: every format is written into a work folder
    // first. Only a complete export replaces files in `out_dir`, each one
    // atomically, so a failed tool leaves the user's folder as it was.
    state.job_started(&args.job_id);
    let folder = state.work_folder("export")?;
    let token = state.cancellation.register(&args.job_id);
    let made = export_file(state, &input, &args.options, folder.path(), &token).await;
    state.cancellation.forget(&args.job_id);
    let saved = made.and_then(|files| save_into(&folder, &files, &out_dir));
    Ok(ExportResult {
        output_paths: folder.finish_with(saved)?,
    })
}

/// Puts each file of an export into the folder of the user, under the name of
/// the input. An export never replaces its own input: a PDF/A next to the
/// PDF gets ` (2)`.
fn save_into(folder: &WorkFolder, files: &[RunFile], out_dir: &Path) -> AppResult<Vec<String>> {
    let save = |file: &RunFile| {
        let name = OutputName::of(file);
        let mut target = out_dir.join(name.numbered(1));
        if target.exists() && is_same_file(&target, file.origin()).map_err(AppError::from)? {
            target = out_dir.join(name.numbered(2));
        }
        folder.commit(file.path(), &target)?;
        Ok(target.display().to_string())
    };
    files.iter().map(save).collect()
}

/// Writes the export of `input` into `dir`, a folder in a work folder that
/// holds nothing else. The files have names of their own there; `RunFile` has
/// the name for the user. The tool and the Pipeline step call it.
pub(crate) async fn export_file(
    state: &AppState,
    input: &RunFile,
    options: &ExportOptions,
    dir: &Path,
    token: &CancellationToken,
) -> AppResult<Vec<RunFile>> {
    let run = Export {
        state,
        input: input.path(),
        dir,
        token,
    };
    let made = match options.format {
        ExportFormat::Png => return run.pictures(input, "png", "png").await,
        ExportFormat::Jpg => return run.pictures(input, "jpeg", "jpg").await,
        ExportFormat::Tiff => run.through_mutool("tiff", "pages.tiff").await,
        ExportFormat::Html => run.through_mutool("html", "pages.html").await,
        ExportFormat::Txt => run.text().await,
        ExportFormat::Docx => run.through_office("docx").await,
        ExportFormat::Odt => run.through_office("odt").await,
        ExportFormat::Rtf => run.through_office("rtf").await,
        ExportFormat::Epub => run.through_office("epub").await,
        ExportFormat::PdfA => run.pdf_a().await,
    };
    Ok(vec![input.after(made?)])
}

/// One export of one file.
struct Export<'a> {
    state: &'a AppState,
    input: &'a Path,
    dir: &'a Path,
    token: &'a CancellationToken,
}

impl Export<'_> {
    /// One picture for each page.
    async fn pictures(
        &self,
        source: &RunFile,
        format: &str,
        extension: &str,
    ) -> AppResult<Vec<RunFile>> {
        self.through_mutool(format, &format!("%d.{extension}"))
            .await?;
        let pictures = (1..).map(|page| (page, self.dir.join(format!("{page}.{extension}"))));
        let made = pictures.take_while(|(_, picture)| picture.exists());
        Ok(made
            .map(|(page, picture)| source.page(page, picture))
            .collect())
    }

    async fn through_mutool(&self, format: &str, name: &str) -> AppResult<PathBuf> {
        let out = self.dir.join(name);
        let drawn = DrawnFile::of(self.input, self.dir).await?;
        let mupdf = &self.state.mupdf;
        mupdf
            .convert_to_format(&drawn, &out, format, 150, Some(self.token.clone()))
            .await?;
        Ok(out)
    }

    async fn text(&self) -> AppResult<PathBuf> {
        let out = self.dir.join("pages.txt");
        let text = self.state.mupdf.extract_text(self.input).await?;
        tokio::fs::write(&out, text).await.map_err(AppError::from)?;
        Ok(out)
    }

    async fn through_office(&self, format: &str) -> AppResult<PathBuf> {
        let soffice = &self.state.soffice;
        soffice
            .convert(self.input, self.dir, format, Some(self.token.clone()))
            .await
    }

    async fn pdf_a(&self) -> AppResult<PathBuf> {
        let out = self.dir.join("archive.pdf");
        let gs = &self.state.gs;
        gs.convert_to_pdfa(self.input, &out, 2, Some(self.token.clone()))
            .await?;
        Ok(out)
    }
}
