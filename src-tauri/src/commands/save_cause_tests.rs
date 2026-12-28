//! Plan 177 A1, fix round 1, finding 6: a command that saves a document
//! keeps the cause of a failed save (`file_locked`, `disk_full`,
//! `access_denied`) up to the front end, which shows it translated.
//!
//! One test per command body. The target is held open with no sharing (as
//! Acrobat does), so the save fails with `file_locked`, and the target keeps
//! its bytes. The four Organize commands share `run_organize`; each test
//! gives it the job of its own command. Before the fix these commands gave
//! `internal` with the text "file_locked", which the front end cannot
//! translate.

use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::util::atomic_write::SaveError;
use std::path::{Path, PathBuf};

const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/pdfs/sample.pdf"
);
/// 50 pages, so a page can be deleted.
const LARGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pdfs/large.pdf");
const ORIGINAL: &[u8] = b"the user's own file";

/// The user's file, held open by another program.
struct LockedTarget {
    dir: tempfile::TempDir,
    path: PathBuf,
    held: Option<std::fs::File>,
}

fn locked_target() -> LockedTarget {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("users.pdf");
    std::fs::write(&path, ORIGINAL).unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    LockedTarget {
        dir,
        path,
        held: Some(held),
    }
}

impl LockedTarget {
    fn text(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }

    /// The save failed with `file_locked`, the target keeps its bytes, and
    /// the folder holds no temp file.
    fn assert_kept<T: std::fmt::Debug>(mut self, outcome: AppResult<T>) {
        assert!(
            matches!(&outcome, Err(AppError::IoError { detail }) if detail == "file_locked"),
            "expected io_error file_locked, got {outcome:?}"
        );
        drop(self.held.take());
        assert_eq!(std::fs::read(&self.path).unwrap(), ORIGINAL);
        assert_eq!(std::fs::read_dir(self.dir.path()).unwrap().count(), 1);
    }
}

/// An `AppState` with `work` as its work folder (a unit test never uses the
/// work folder of the installed app).
fn state(work: &tempfile::TempDir) -> AppState {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    AppState::new(pool).with_work_root(work.path().to_path_buf())
}

fn job() -> String {
    "save-cause-test".into()
}

/// A copy of sample.pdf with an OCR text layer of one word, next to the
/// target; the caller deletes it before `assert_kept`.
fn ocr_layer_copy(target: &LockedTarget) -> PathBuf {
    let copy = target.dir.path().join("ocr-layer.pdf");
    let hocr = "<span class='ocrx_word' title='bbox 10 20 100 50; x_wconf 95'>Hello</span>";
    crate::commands::ocr::inject_text_layers(
        Path::new(SAMPLE),
        &copy,
        &crate::services::ocr_engine::OcrOptions::default(),
        &[(0, hocr.to_string(), 200, 200)],
    )
    .unwrap();
    copy
}

#[tokio::test]
async fn apply_annotations_keeps_the_save_cause() {
    let target = locked_target();
    let args = super::edit_annotations::ApplyAnnotsArgs {
        input: SAMPLE.into(),
        output: target.text(),
        annotations: Vec::new(),
        replaced: Vec::new(),
        job_id: job(),
    };
    let outcome = super::edit_annotations::apply_annotations(&args).await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn set_form_values_keeps_the_save_cause() {
    let target = locked_target();
    let args = super::edit_forms::SetFormArgs {
        input: SAMPLE.into(),
        output: target.text(),
        updates: Vec::new(),
        job_id: job(),
    };
    let outcome = super::edit_forms::write_form_values(&args).await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn replace_run_keeps_the_save_cause() {
    let target = locked_target();
    let source = ocr_layer_copy(&target);
    let runs = crate::services::text_edit::extract_runs(&source).unwrap();
    let run = runs.first().expect("the OCR layer has a text run");
    let args = super::edit_text::ReplaceRunArgs {
        input: source.to_string_lossy().into_owned(),
        output: target.text(),
        page_index: run.page,
        operator_index: run.operator_index,
        new_text: run.text.clone(),
        job_id: job(),
    };
    let outcome = super::edit_text::replace_text_run(&args).await;
    std::fs::remove_file(&source).unwrap();
    target.assert_kept(outcome);
}

#[tokio::test]
async fn replace_run_redaction_keeps_the_save_cause() {
    let target = locked_target();
    let args = super::edit_text::RedactReplaceArgs {
        input: SAMPLE.into(),
        output: target.text(),
        page_index: 0,
        rect: [72.0, 700.0, 200.0, 20.0],
        new_text: "new".into(),
        font_size: 12.0,
        job_id: job(),
    };
    let outcome = super::edit_text::redact_and_replace(&args).await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn edit_ocr_words_keeps_the_save_cause() {
    let target = locked_target();
    let ocr_pdf = ocr_layer_copy(&target);
    let words = crate::services::ocr_edit::list_page_words(&ocr_pdf, 0).unwrap();
    let word = words.words.first().expect("the OCR layer has a word");
    let args = super::ocr_edit::EditOcrWordsArgs {
        input: ocr_pdf.to_string_lossy().into_owned(),
        output: target.text(),
        page_index: 0,
        word_ids: vec![word.id],
        replacement: None,
    };
    let outcome = super::ocr_edit::mutate_ocr_words(args).await;
    std::fs::remove_file(&ocr_pdf).unwrap();
    target.assert_kept(outcome);
}

/// Fix round 2, finding 1, the Rust member of the class: a step after the
/// committed save. The OCR layer of this test names its cache row, and the
/// database has no OCR cache table, so the removal of the row fails.
#[tokio::test]
async fn a_saved_ocr_edit_stays_a_success_when_its_cache_row_cannot_be_removed() {
    let dir = tempfile::tempdir().unwrap();
    let ocr_pdf = dir.path().join("ocr-layer.pdf");
    let hocr = "<span class='ocrx_word' title='bbox 10 20 100 50; x_wconf 95'>Hello</span>";
    let page = crate::commands::ocr::RecognizedOcrPage {
        page_index: 0,
        words: crate::services::ocr_engine::parse_hocr_word(hocr),
        pixel_width: 200,
        pixel_height: 200,
        cache_hit: false,
        cache_key: Some(crate::persistence::ocr_cache::OcrCacheKey {
            file_sha256: "0".repeat(64),
            page_index: 0,
            dpi: 300,
            language: "eng".into(),
            engine: "tesseract".into(),
        }),
    };
    crate::commands::ocr::inject_word_layers(
        Path::new(SAMPLE),
        &ocr_pdf,
        &crate::services::ocr_engine::OcrOptions::default(),
        &[page],
    )
    .unwrap();
    let words = crate::services::ocr_edit::list_page_words(&ocr_pdf, 0).unwrap();
    let word = words.words.first().expect("the OCR layer has a word").id;
    let saved = dir.path().join("saved.pdf");
    let args = super::ocr_edit::EditOcrWordsArgs {
        input: ocr_pdf.to_string_lossy().into_owned(),
        output: saved.to_string_lossy().into_owned(),
        page_index: 0,
        word_ids: vec![word],
        replacement: None,
    };
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();

    let outcome = super::ocr_edit::edit_words(&pool, args).await.unwrap();

    assert_eq!(outcome.removed_word_ids, vec![word]);
    assert!(!outcome.cache_invalidated);
    let left = crate::services::ocr_edit::list_page_words(&saved, 0).unwrap();
    assert!(left.words.is_empty(), "the saved file has no word");
}

#[tokio::test]
async fn extract_pages_keeps_the_save_cause() {
    let target = locked_target();
    let args = super::extract::ExtractArgs {
        input: SAMPLE.into(),
        pages: vec![1],
        output: target.text(),
        job_id: job(),
    };
    let outcome = super::extract::extract_into(&args).await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn merge_pdfs_keeps_the_save_cause() {
    let target = locked_target();
    let args = super::merge::MergeArgs {
        inputs: vec![SAMPLE.into(), SAMPLE.into()],
        output: target.text(),
        job_id: job(),
    };
    let outcome = super::merge::merge_into(&args, |_| ()).await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn rotate_pages_keeps_the_save_cause() {
    use crate::services::pdf_editor::rotate_pages;
    let target = locked_target();
    let output = target.path.clone();
    let outcome = super::organize::run_organize(
        move || rotate_pages(Path::new(SAMPLE), &[(1, 90)], &output),
        &target.text(),
    )
    .await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn delete_pages_keeps_the_save_cause() {
    use crate::services::pdf_editor::delete_pages;
    let target = locked_target();
    let output = target.path.clone();
    let outcome = super::organize::run_organize(
        move || delete_pages(Path::new(LARGE), &[1], &output),
        &target.text(),
    )
    .await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn reorder_pages_keeps_the_save_cause() {
    use crate::services::pdf_editor::reorder_pages;
    let target = locked_target();
    let output = target.path.clone();
    let outcome = super::organize::run_organize(
        move || reorder_pages(Path::new(SAMPLE), &[1], &output),
        &target.text(),
    )
    .await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn insert_blank_page_keeps_the_save_cause() {
    use crate::services::pdf_editor::insert_blank_page;
    let target = locked_target();
    let output = target.path.clone();
    let outcome = super::organize::run_organize(
        move || insert_blank_page(Path::new(SAMPLE), -1, &output, 595.0, 842.0),
        &target.text(),
    )
    .await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn crop_keeps_the_save_cause() {
    let target = locked_target();
    let args: super::crop::CropArgs = serde_json::from_value(serde_json::json!({
        "input": SAMPLE,
        "output": target.text(),
        "page_index": 0,
        "bbox": [10.0, 10.0, 300.0, 300.0],
        "auto_detect": false,
        "apply_to_all_pages": true,
        "job_id": job(),
    }))
    .unwrap();
    let work = tempfile::tempdir().unwrap();
    let outcome = super::crop::crop_pdf(&state(&work), args).await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn optimize_keeps_the_save_cause() {
    let target = locked_target();
    let args: super::optimize::OptimizeArgs = serde_json::from_value(serde_json::json!({
        "input": SAMPLE,
        "output": target.text(),
        "linearize": false,
        "remove_unused": false,
        "subset_fonts": false,
        "object_streams": false,
        "strip_metadata": true,
        "flatten_annotations": false,
        "remove_form_data": false,
        "make_searchable_ocr": null,
        "convert_pdfa": null,
        "job_id": job(),
    }))
    .unwrap();
    let work = tempfile::tempdir().unwrap();
    let outcome = super::optimize::optimize_pdf(&state(&work), args).await;
    target.assert_kept(outcome);
}

#[tokio::test]
async fn save_document_keeps_the_save_cause() {
    let target = locked_target();
    let work = tempfile::tempdir().unwrap();
    let outcome = super::workspace::replace_document(
        work.path().to_path_buf(),
        SAMPLE.into(),
        target.path.clone(),
        None,
    )
    .await;
    target.assert_kept(outcome);
}

/// The commands that run their job with `run_blocking` (OCR, Split, image
/// import, project export) get the cause through this conversion, also
/// when the job adds context to the error.
#[test]
fn an_anyhow_chain_with_context_keeps_the_save_cause() {
    for (cause, detail) in [
        (SaveError::Locked, "file_locked"),
        (SaveError::DiskFull, "disk_full"),
        (SaveError::Denied, "access_denied"),
    ] {
        let error = anyhow::Error::from(cause).context("save the OCR copy");
        let app: AppError = error.into();
        assert!(
            matches!(&app, AppError::IoError { detail: got } if got == detail),
            "{detail}: got {app:?}"
        );
    }
}
