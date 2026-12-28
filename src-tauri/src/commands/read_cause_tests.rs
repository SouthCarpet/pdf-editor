//! Plan 177 A1, fix round 2, finding 3: a command that reads the file of a
//! document keeps the cause when another program holds that file. The front
//! end then shows "The file is open in another program", not an internal
//! error and not "the PDF is corrupted".
//!
//! One test per command body that reads the shown file. The input is a real
//! PDF that is held open with no sharing (as a program with an exclusive
//! lock does), so the read fails with Windows error 32. Each test expects
//! `io_error` with the detail `file_locked`, the input with its bytes and no
//! output file. Before the fix these bodies gave `internal` or
//! `pdf_corrupted` with the text of the Windows error.

use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use std::path::{Path, PathBuf};

const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/pdfs/sample.pdf"
);

/// The file that the tab shows, held open by another program.
struct LockedInput {
    dir: tempfile::TempDir,
    path: PathBuf,
    original: Vec<u8>,
    held: Option<std::fs::File>,
}

fn locked_input() -> LockedInput {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shown.pdf");
    let original = std::fs::read(SAMPLE).unwrap();
    std::fs::write(&path, &original).unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    LockedInput {
        dir,
        path,
        original,
        held: Some(held),
    }
}

impl LockedInput {
    fn text(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }

    /// The output that the command must not write.
    fn output(&self) -> PathBuf {
        self.dir.path().join("output.pdf")
    }

    fn output_text(&self) -> String {
        self.output().to_string_lossy().into_owned()
    }

    /// The read failed with `file_locked`, the input keeps its bytes, and
    /// the folder holds the input only.
    fn assert_cause<T: std::fmt::Debug>(mut self, outcome: AppResult<T>) {
        assert!(
            matches!(&outcome, Err(AppError::IoError { detail }) if detail == "file_locked"),
            "expected io_error file_locked, got {outcome:?}"
        );
        drop(self.held.take());
        assert_eq!(std::fs::read(&self.path).unwrap(), self.original);
        assert_eq!(std::fs::read_dir(self.dir.path()).unwrap().count(), 1);
    }
}

/// An `AppState` with `work` as its work folder.
fn state(work: &tempfile::TempDir) -> AppState {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    AppState::new(pool).with_work_root(work.path().to_path_buf())
}

fn job() -> String {
    "read-cause-test".into()
}

#[tokio::test]
async fn apply_annotations_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args = super::edit_annotations::ApplyAnnotsArgs {
        input: input.text(),
        output: input.output_text(),
        annotations: Vec::new(),
        replaced: Vec::new(),
        job_id: job(),
    };
    let outcome = super::edit_annotations::apply_annotations(&args).await;
    input.assert_cause(outcome);
}

/// The save flow reads the form fields of the shown file with this body.
#[tokio::test]
async fn read_form_fields_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let outcome = super::edit_forms::read_fields(input.path.clone()).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn extract_runs_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let outcome = super::edit_text::text_runs(input.path.clone()).await;
    input.assert_cause(outcome);
}

/// Compare reads the page count of both documents before it renders them.
#[tokio::test]
async fn compare_keeps_the_cause_of_a_locked_document() {
    let input = locked_input();
    let outcome = super::compare::page_counts(Path::new(SAMPLE), &input.path).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn set_form_values_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args = super::edit_forms::SetFormArgs {
        input: input.text(),
        output: input.output_text(),
        updates: Vec::new(),
        job_id: job(),
    };
    let outcome = super::edit_forms::write_form_values(&args).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn replace_run_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args = super::edit_text::ReplaceRunArgs {
        input: input.text(),
        output: input.output_text(),
        page_index: 0,
        operator_index: 0,
        new_text: "new".into(),
        job_id: job(),
    };
    let outcome = super::edit_text::replace_text_run(&args).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn replace_run_redaction_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args = super::edit_text::RedactReplaceArgs {
        input: input.text(),
        output: input.output_text(),
        page_index: 0,
        rect: [72.0, 700.0, 200.0, 20.0],
        new_text: "new".into(),
        font_size: 12.0,
        job_id: job(),
    };
    let outcome = super::edit_text::redact_and_replace(&args).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn list_ocr_words_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let outcome = super::ocr_edit::list_ocr_page_words_cmd(input.text(), 0).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn edit_ocr_words_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args = super::ocr_edit::EditOcrWordsArgs {
        input: input.text(),
        output: input.output_text(),
        page_index: 0,
        word_ids: vec![0],
        replacement: None,
    };
    let outcome = super::ocr_edit::mutate_ocr_words(args).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn extract_pages_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args = super::extract::ExtractArgs {
        input: input.text(),
        pages: vec![1],
        output: input.output_text(),
        job_id: job(),
    };
    let outcome = super::extract::extract_into(&args).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn merge_pdfs_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args = super::merge::MergeArgs {
        inputs: vec![SAMPLE.into(), input.text()],
        output: input.output_text(),
        job_id: job(),
    };
    let outcome = super::merge::merge_into(&args, |_| ()).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn organize_keeps_the_cause_of_a_locked_input() {
    use crate::services::pdf_editor::rotate_pages;
    let input = locked_input();
    let (source, output) = (input.path.clone(), input.output());
    let outcome = super::organize::run_organize(
        move || rotate_pages(&source, &[(1, 90)], &output),
        &input.output_text(),
    )
    .await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn crop_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args: super::crop::CropArgs = serde_json::from_value(serde_json::json!({
        "input": input.text(),
        "output": input.output_text(),
        "page_index": 0,
        "bbox": [10.0, 10.0, 300.0, 300.0],
        "auto_detect": false,
        "apply_to_all_pages": true,
        "job_id": job(),
    }))
    .unwrap();
    let work = tempfile::tempdir().unwrap();
    let outcome = super::crop::crop_pdf(&state(&work), args).await;
    input.assert_cause(outcome);
}

#[tokio::test]
async fn optimize_keeps_the_cause_of_a_locked_input() {
    let input = locked_input();
    let args: super::optimize::OptimizeArgs = serde_json::from_value(serde_json::json!({
        "input": input.text(),
        "output": input.output_text(),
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
    input.assert_cause(outcome);
}

/// Opening a document that another program holds: the cause is the lock,
/// not a damaged PDF.
#[test]
fn open_document_keeps_the_cause_of_a_locked_file() {
    let input = locked_input();
    let outcome = crate::services::workspace::inspect_document(Path::new(&input.text()));
    input.assert_cause(outcome);
}
