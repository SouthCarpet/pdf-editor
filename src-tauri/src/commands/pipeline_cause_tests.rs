//! Plan 177 A1, fix round 2, finding 3: a Pipeline run that fails on a file
//! gives the key of the error and its values as two fields, in the report
//! row and in the error event. The front end translates the pair, so the
//! user reads "The file is open in another program". Before the fix the row
//! and the event held one formatted text ("io_error: file_locked"), and the
//! front end showed it as a general I/O error.
//!
//! The tests call the bodies of the two run commands. A file is held open
//! with no sharing (as a program with an exclusive lock does). The oracle is
//! the exact list of report rows and the exact list of error events.

use crate::app_state::AppState;
use crate::commands::pipeline_run::{run_on_each, run_on_files, PipelineRunArgs};
use crate::error::{AppError, ErrorData};
use crate::pipeline::dag::{
    NodeError, NodeKind, Pipeline, PipelineEdge, PipelineNode, PipelineRunReport,
};
use crate::util::progress::{ProgressEvent, ProgressReporter};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/pdfs/sample.pdf"
);
const USERS_BYTES: &[u8] = b"the user's own file";

/// A folder with the inputs, a folder for the outputs, a work folder and an
/// `AppState` that uses it.
struct Setup {
    inputs: TempDir,
    out: TempDir,
    _work: TempDir,
    state: AppState,
}

fn setup() -> Setup {
    let work = tempfile::tempdir().unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    let state = AppState::new(pool).with_work_root(work.path().to_path_buf());
    Setup {
        inputs: tempfile::tempdir().unwrap(),
        out: tempfile::tempdir().unwrap(),
        _work: work,
        state,
    }
}

impl Setup {
    /// A copy of sample.pdf with this name in the input folder.
    fn input(&self, name: &str) -> PathBuf {
        let path = self.inputs.path().join(name);
        std::fs::copy(SAMPLE, &path).unwrap();
        path
    }

    /// A file of the user at the place where the Save step writes `name`.
    fn users_output(&self, name: &str) -> PathBuf {
        let path = self.out.path().join(name);
        std::fs::write(&path, USERS_BYTES).unwrap();
        path
    }

    /// Rotate page 1, then save as `saved.pdf` in the output folder.
    fn rotate_then_save(&self) -> Pipeline {
        let rotations = vec![[1, 90]];
        Pipeline {
            nodes: vec![
                node("rotate", NodeKind::OrganizeRotate { rotations }),
                self.save("saved"),
            ],
            edges: vec![PipelineEdge {
                from: "rotate".into(),
                to: "save".into(),
            }],
        }
    }

    /// Save each input as `<stem>-out.pdf` in the output folder.
    fn save_only(&self) -> Pipeline {
        Pipeline {
            nodes: vec![self.save("{stem}-out")],
            edges: Vec::new(),
        }
    }

    fn save(&self, name_template: &str) -> PipelineNode {
        let dir = text(self.out.path());
        let name_template = name_template.to_string();
        node("save", NodeKind::Save { dir, name_template })
    }
}

fn node(id: &str, kind: NodeKind) -> PipelineNode {
    PipelineNode {
        id: id.into(),
        kind,
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Another program holds `path` open and shares nothing.
fn hold_open(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

/// The error of each error event of a run.
type ErrorEvents = Vec<ErrorData>;

fn error_events(mut receiver: tokio::sync::mpsc::Receiver<ProgressEvent>) -> ErrorEvents {
    let mut errors = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        if let ProgressEvent::Error { error, .. } = event {
            errors.push(error);
        }
    }
    errors
}

/// Runs the body of `pipeline_run_cmd` over `inputs`.
async fn run_files(
    s: &Setup,
    pipeline: Pipeline,
    inputs: &[&Path],
) -> (PipelineRunReport, ErrorEvents) {
    let (sender, receiver) = tokio::sync::mpsc::channel(64);
    let reporter = ProgressReporter::new("pipeline-cause".into(), sender);
    let args = PipelineRunArgs {
        pipeline,
        inputs: inputs.iter().map(|path| text(path)).collect(),
        job_id: "pipeline-cause".into(),
    };
    let report = run_on_files(&s.state, &args, &reporter, CancellationToken::new()).await;
    drop(reporter);
    (report, error_events(receiver))
}

fn io_error(cause: &str) -> ErrorData {
    ErrorData {
        key: "io_error".into(),
        data: serde_json::json!({ "detail": cause }),
    }
}

fn locked_row(input: &Path) -> NodeError {
    NodeError {
        input: text(input),
        error: io_error("file_locked"),
    }
}

fn locked_event() -> ErrorEvents {
    vec![io_error("file_locked")]
}

/// Input: the Save step must replace a file that another program holds.
/// Expected: one row and one event with `io_error` and `file_locked` as two
/// fields; the file of the user keeps its bytes.
#[tokio::test]
async fn a_locked_save_target_gives_a_typed_row_and_a_typed_event() {
    let s = setup();
    let input = s.input("report.pdf");
    let target = s.users_output("saved.pdf");
    let held = hold_open(&target);

    let (report, events) = run_files(&s, s.rotate_then_save(), &[&input]).await;
    drop(held);

    assert_eq!(report.errors, vec![locked_row(&input)]);
    assert_eq!((report.success, report.failed), (0, 1));
    assert_eq!(events, locked_event());
    assert_eq!(std::fs::read(&target).unwrap(), USERS_BYTES);
}

/// Input: another program holds the input file, so the first step cannot
/// read it. Expected: the same typed row and event; no output file.
#[tokio::test]
async fn a_locked_input_gives_a_typed_row_and_a_typed_event() {
    let s = setup();
    let input = s.input("report.pdf");
    let held = hold_open(&input);

    let (report, events) = run_files(&s, s.rotate_then_save(), &[&input]).await;
    drop(held);

    assert_eq!(report.errors, vec![locked_row(&input)]);
    assert_eq!(events, locked_event());
    assert_eq!(std::fs::read_dir(s.out.path()).unwrap().count(), 0);
}

/// Input: a folder run over two files; another program holds the output of
/// the second one. Expected: the first file is saved, and the second file
/// has one typed row.
#[tokio::test]
async fn a_folder_run_gives_a_typed_row_for_the_file_that_failed() {
    let s = setup();
    let first = s.input("first.pdf");
    let second = s.input("second.pdf");
    let target = s.users_output("second-out.pdf");
    let held = hold_open(&target);
    let (sender, _receiver) = tokio::sync::mpsc::channel(64);
    let reporter = ProgressReporter::new("pipeline-cause".into(), sender);

    let report = run_on_each(
        &s.state,
        &s.save_only(),
        &[first, second.clone()],
        &reporter,
        CancellationToken::new(),
    )
    .await;
    drop(held);

    assert_eq!(report.errors, vec![locked_row(&second)]);
    assert_eq!((report.success, report.failed), (1, 1));
    assert_eq!(
        report.output_paths,
        vec![text(&s.out.path().join("first-out.pdf"))]
    );
}

/// Input: a folder run that the user cancelled before its first file.
/// Expected: one row with the key `cancelled` and no detail; no output.
#[tokio::test]
async fn a_cancelled_folder_run_gives_a_cancelled_row() {
    let s = setup();
    let input = s.input("report.pdf");
    let (sender, _receiver) = tokio::sync::mpsc::channel(64);
    let reporter = ProgressReporter::new("pipeline-cause".into(), sender);
    let token = CancellationToken::new();
    token.cancel();

    let report = run_on_each(
        &s.state,
        &s.rotate_then_save(),
        std::slice::from_ref(&input),
        &reporter,
        token,
    )
    .await;

    let cancelled = NodeError {
        input: text(&input),
        error: ErrorData::of(&AppError::Cancelled),
    };
    assert_eq!(report.errors, vec![cancelled]);
    assert_eq!(std::fs::read_dir(s.out.path()).unwrap().count(), 0);
}

/// Plan 177 A5, controller call 22. Input: the Save step must replace a file
/// with a digital signature. Expected: a typed row, and the file stays.
#[tokio::test]
async fn a_signed_save_target_gives_a_typed_row_and_stays() {
    let signed: &[u8] = include_bytes!("../../tests/fixtures/signed/pyhanko-rsa.pdf");
    let s = setup();
    let input = s.input("report.pdf");
    let target = s.users_output("saved.pdf");
    std::fs::write(&target, signed).unwrap();

    let (report, events) = run_files(&s, s.rotate_then_save(), &[&input]).await;

    let kept = io_error("signed_file_kept");
    assert_eq!(events, std::slice::from_ref(&kept));
    assert_eq!(report.errors[0].error, kept);
    assert!(std::fs::read(&target).unwrap() == signed, "it was replaced");
}
