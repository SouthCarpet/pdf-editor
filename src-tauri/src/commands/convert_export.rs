// Phase 9 Task 55 — Convert Export tool. The pictures, TXT and HTML come from
// mutool, the office formats from LibreOffice, and PDF/A from Ghostscript.
// The Pipeline step has the same `ExportOptions` and calls the same
// `export_file`.
use crate::app_state::AppState;
use crate::error::{on_blocking_thread, run_blocking, AppError, AppResult, Reason};
use crate::pipeline::output_name::OutputName;
use crate::pipeline::run_file::RunFile;
use crate::services::drawn_file::DrawnFile;
use crate::services::page_pictures::{write_jpeg, write_tiff};
use crate::services::pages::{total_and_claim, PageChoice};
use crate::services::pdf_editor;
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
    pub pages: PageChoice,
    /// PNG, JPG and TIFF: 72 to 600 dots per inch.
    pub dpi: u16,
    /// PNG, JPG and TIFF: grey in place of colour.
    pub grey: bool,
    /// JPG: 1 to 100.
    pub jpeg_quality: u8,
    /// PDF/A: 1, 2 or 3 for 1b, 2b or 3b.
    pub pdfa_version: u8,
}

#[cfg(test)]
impl ExportOptions {
    /// The options that the tool shows first.
    pub(crate) fn of(format: ExportFormat) -> Self {
        Self {
            format,
            pages: PageChoice::All,
            dpi: 150,
            grey: false,
            jpeg_quality: 90,
            pdfa_version: 2,
        }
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

    // Plan 177 A1 fix round 1: every format is written into a work folder
    // first. Only a complete export replaces files in `out_dir`, each one
    // atomically, so a failed tool leaves the user's folder as it was.
    let job = state.begin_job(&args.job_id);
    let folder = state.work_folder("export")?;
    let made = export_file(state, &input, &args.options, folder.path(), &job.cancel).await;
    let saved = made.and_then(|files| save_into(&folder, &files, &out_dir, &job.cancel));
    Ok(ExportResult {
        output_paths: folder.finish_with(saved)?,
    })
}

/// Puts each file of an export into the folder of the user, under the name of
/// the input. An export never replaces its own input: a PDF/A next to the
/// PDF gets ` (2)`.
fn save_into(
    folder: &WorkFolder,
    files: &[RunFile],
    out_dir: &Path,
    cancel: &CancellationToken,
) -> AppResult<Vec<String>> {
    let target_of = |file: &RunFile| {
        let name = OutputName::of(file);
        let mut target = out_dir.join(name.numbered(1));
        if target.exists() && is_same_file(&target, file.origin()).map_err(AppError::from)? {
            target = out_dir.join(name.numbered(2));
        }
        Ok((file.path().to_path_buf(), target))
    };
    std::fs::create_dir_all(out_dir)?;
    let results: AppResult<Vec<(PathBuf, PathBuf)>> = files.iter().map(target_of).collect();
    let results = results?;
    folder.commit_results(&results, cancel)?;
    let targets = results.iter().map(|(_, to)| to.display().to_string());
    Ok(targets.collect())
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
    // Also for all pages: mutool leaves out a page that it cannot read, and the
    // pages after the number that `/Count` says.
    let (total, count_is_right) = total_and_claim(input.path()).await?;
    let chosen = if options.pages == PageChoice::All && count_is_right {
        None
    } else {
        Some(options.pages.of(total)?)
    };
    let copy = match &chosen {
        Some(pages) => Some(copy_with_pages(input.path(), pages, dir).await?),
        None => None,
    };
    let run = Export {
        state,
        input: copy.as_deref().unwrap_or(input.path()),
        options,
        dir,
        token,
    };
    let made = match options.format {
        ExportFormat::Png | ExportFormat::Jpg => {
            let pictures = run.pictures().await?;
            return Ok(numbered(input, pictures, chosen.as_deref()));
        }
        ExportFormat::Tiff => run.tiff().await,
        ExportFormat::Html => run.html().await,
        ExportFormat::Txt => run.text().await,
        ExportFormat::Docx | ExportFormat::Odt | ExportFormat::Rtf => run.text_document().await,
        ExportFormat::Epub => run.book().await,
        ExportFormat::PdfA => run.pdf_a().await,
    };
    Ok(vec![input.after(made?)])
}

/// The pictures of the pages, each with the number of its page in the document
/// of the user. `chosen` is `None` for all pages.
fn numbered(input: &RunFile, pictures: Vec<PathBuf>, chosen: Option<&[u32]>) -> Vec<RunFile> {
    let number = |at: usize| chosen.map_or(at + 1, |pages| pages[at] as usize);
    let pictures = pictures.into_iter().enumerate();
    pictures
        .map(|(at, picture)| input.page(number(at), picture))
        .collect()
}

/// A work copy of `input` with `pages` only, so each format gets its pages in
/// one way. The file of the user does not change.
async fn copy_with_pages(input: &Path, pages: &[u32], dir: &Path) -> AppResult<PathBuf> {
    if pages.is_empty() {
        return Err(Reason::NoPages.into());
    }
    let (input, pages, copy) = (input.to_path_buf(), pages.to_vec(), dir.join("chosen.pdf"));
    run_blocking(move || {
        pdf_editor::extract_pages(&input, &pages, &copy)?;
        Ok(copy)
    })
    .await
}

/// One export of one file.
struct Export<'a> {
    state: &'a AppState,
    input: &'a Path,
    options: &'a ExportOptions,
    dir: &'a Path,
    token: &'a CancellationToken,
}

impl Export<'_> {
    fn dpi(&self) -> u16 {
        self.options.dpi.clamp(72, 600)
    }

    /// One PNG or JPG for each page, in the order of the pages.
    async fn pictures(&self) -> AppResult<Vec<PathBuf>> {
        let drawn = self.drawn_pages().await?;
        if !matches!(self.options.format, ExportFormat::Jpg) {
            return Ok(drawn);
        }
        let (quality, dpi, token) = (self.options.jpeg_quality, self.dpi(), self.token.clone());
        on_blocking_thread(move || {
            let write = |png: &PathBuf| {
                if token.is_cancelled() {
                    return Err(AppError::Cancelled);
                }
                let jpg = png.with_extension("jpg");
                write_jpeg(png, &jpg, quality, dpi).map(|()| jpg)
            };
            drawn.iter().map(write).collect()
        })
        .await
    }

    /// All pages in one file.
    async fn tiff(&self) -> AppResult<PathBuf> {
        let drawn = self.drawn_pages().await?;
        let (out, dpi, token) = (self.dir.join("pages.tiff"), self.dpi(), self.token.clone());
        on_blocking_thread(move || write_tiff(&drawn, &out, dpi, &token).map(|()| out)).await
    }

    /// A PNG of each page: `1.png`, `2.png` and so on.
    async fn drawn_pages(&self) -> AppResult<Vec<PathBuf>> {
        let colours = if self.options.grey { "gray" } else { "rgb" };
        let options = format!("resolution={},colorspace={colours}", self.dpi());
        self.through_mutool("png", &options, "%d.png").await?;
        let pictures = (1..).map(|page| self.dir.join(format!("{page}.png")));
        Ok(pictures.take_while(|picture| picture.exists()).collect())
    }

    async fn html(&self) -> AppResult<PathBuf> {
        self.through_mutool("html", "resolution=150", "pages.html")
            .await
    }

    async fn text(&self) -> AppResult<PathBuf> {
        self.through_mutool("text", "preserve-images=no", "pages.txt")
            .await
    }

    async fn through_mutool(&self, format: &str, options: &str, name: &str) -> AppResult<PathBuf> {
        let out = self.dir.join(name);
        let drawn = DrawnFile::of(self.input, self.dir).await?;
        let mupdf = &self.state.mupdf;
        mupdf
            .convert_to_format(&drawn, &out, format, options, Some(self.token.clone()))
            .await?;
        Ok(out)
    }

    async fn text_document(&self) -> AppResult<PathBuf> {
        if matches!(self.options.format, ExportFormat::Odt) {
            return self.office(self.input, "odt").await;
        }
        let docx = self.office(self.input, "docx").await?;
        if matches!(self.options.format, ExportFormat::Docx) {
            return Ok(docx);
        }
        // LibreOffice writes the text of a PDF into an RTF as shapes that show
        // nothing. The way over a DOCX gives text.
        self.office(&docx, "rtf").await
    }

    /// LibreOffice reads the text of a PDF as frames, and its EPUB has no
    /// frames, so the book would be empty. The HTML of the pages has the text.
    async fn book(&self) -> AppResult<PathBuf> {
        let html = self.html().await?;
        self.office(&html, "epub").await
    }

    async fn office(&self, source: &Path, format: &str) -> AppResult<PathBuf> {
        let soffice = &self.state.soffice;
        soffice
            .convert(source, self.dir, format, Some(self.token.clone()))
            .await
    }

    async fn pdf_a(&self) -> AppResult<PathBuf> {
        let out = self.dir.join("archive.pdf");
        let version = self.options.pdfa_version.clamp(1, 3);
        let gs = &self.state.gs;
        gs.convert_to_pdfa(self.input, &out, version, Some(self.token.clone()))
            .await?;
        Ok(out)
    }
}
