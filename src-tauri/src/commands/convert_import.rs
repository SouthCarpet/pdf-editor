// Phase 9 Task 56 — Convert Import tool (images / office → PDF).
//
// Heuristic: if all inputs are recognised raster formats, assemble them
// into a single PDF in-process via `image_to_pdf::images_to_pdf` (Phase 5
// Task 31), as the step of the Pipeline does for each picture. Otherwise there
// is exactly one input: mutool lays out an ePub, and LibreOffice converts the
// others (DOCX/ODT/XLSX/PPTX/RTF/HTML/TXT). LibreOffice does not read an ePub.
use crate::app_state::AppState;
use crate::error::reason::name_of;
use crate::error::{on_blocking_thread, AppError, AppResult, Reason};
use crate::services::epub::{self, Epub};
use crate::services::image_to_pdf::{images_to_pdf, ImportPage};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct ImportArgs {
    pub inputs: Vec<String>,
    pub output: String,
    /// The page around each picture. A document has pages of its own.
    pub page: ImportPage,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ImportResult {
    pub output_paths: Vec<String>,
}

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "tif", "tiff", "bmp"];

/// A file that the app puts on a page by itself, by its name.
pub(crate) fn is_picture(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|name| IMAGE_EXTS.contains(&name.to_ascii_lowercase().as_str()))
}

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
        return Err(Reason::NoFile.into());
    }
    let inputs: Vec<PathBuf> = args.inputs.iter().map(PathBuf::from).collect();

    let output = PathBuf::from(&args.output);
    let job = state.begin_job(&args.job_id);
    if inputs.iter().all(|input| is_picture(input)) {
        let (step, page) = (job.steps(inputs.len()), args.page);
        let make = move |file: &Path| images_to_pdf(&inputs, file, &page, step);
        state
            .save_one_result("import", &output, &job.cancel, make)
            .await?;
    } else {
        one_document(state, &inputs, &output, &job.cancel).await?;
    }
    Ok(ImportResult {
        output_paths: vec![args.output],
    })
}

/// Converts one document that is no picture. The new PDF is in `folder`, a work
/// folder of the run. The step of a Pipeline calls it too.
pub(crate) async fn document_to_pdf(
    state: &AppState,
    input: &Path,
    folder: &Path,
    cancel: &CancellationToken,
) -> AppResult<PathBuf> {
    if epub::is_epub(input) {
        return book_to_pdf(state, input, folder, cancel).await;
    }
    let cancel = Some(cancel.clone());
    state.soffice.convert_to_pdf(input, folder, cancel).await
}

/// What mutool writes on a page in the place of a chapter that it cannot read.
const LOST_CHAPTER: &str = "ERROR: cannot find chapter \"";

async fn book_to_pdf(
    state: &AppState,
    book: &Path,
    folder: &Path,
    cancel: &CancellationToken,
) -> AppResult<PathBuf> {
    let unreadable = |detail: String| {
        let file = name_of(book);
        AppError::from(Reason::FileUnreadable { file, detail })
    };
    let path = book.to_path_buf();
    match on_blocking_thread(move || Ok(epub::look_at(&path)?)).await? {
        Epub::Open => {}
        Epub::Locked => {
            let file = name_of(book);
            return Err(Reason::EpubLocked { file }.into());
        }
        Epub::NoBook => return Err(unreadable(String::new())),
    }
    let output = folder.join("book.pdf");
    let made = state.mupdf.epub_to_pdf(book, &output, Some(cancel.clone()));
    made.await.map_err(|error| match error {
        AppError::SidecarFailed { stderr_tail, .. } => {
            unreadable(stderr_tail.lines().last().unwrap_or_default().into())
        }
        other => other,
    })?;
    let text = state.mupdf.extract_text(&output).await?;
    match text.lines().any(|line| line.starts_with(LOST_CHAPTER)) {
        true => Err(unreadable(String::new())),
        false => Ok(output),
    }
}

/// LibreOffice writes `<input stem>.pdf` into its output folder (and its
/// profile below it). Plan 177 A1 fix round 1: that folder is a work
/// folder, never the user's folder; the result then replaces `output`
/// atomically.
async fn one_document(
    state: &AppState,
    inputs: &[PathBuf],
    output: &Path,
    cancel: &CancellationToken,
) -> AppResult<()> {
    let [input] = inputs else {
        return Err(Reason::ImportOneDocument.into());
    };
    let folder = state.work_folder("import")?;
    let converted = document_to_pdf(state, input, folder.path(), cancel).await;
    let committed = converted.and_then(|pdf| {
        let target = output.to_path_buf();
        folder.commit_results(&[(pdf, target)], cancel)
    });
    folder.finish_with(committed)
}
