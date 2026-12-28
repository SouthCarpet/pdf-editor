//! Plan 177 A1, fix round 2, finding 6: a tool that makes stage files (an
//! external program, or a chain of steps) writes them into a folder of the
//! run in the app work folder, never into the OS temp folder. The start
//! cleanup and its retry then cover a file that stays.
//!
//! How a test sees a stage file: the folder of a run is removed when the run
//! ends, so a look after the run shows nothing. `watched` polls the run by
//! hand and lists the work folder before each step of the run. A blocking
//! thread writes a stage file and then wakes the run; the run can remove
//! its folder only when it is polled again, and the list is made before
//! that poll. So every stage file of a blocking step is in a list, with no
//! timing guess.
//!
//! The steps here run without a sidecar (lopdf steps). The class test
//! `util::atomic_write_class_tests::no_live_code_asks_for_the_os_temp_folder`
//! covers every tool, the sidecar steps included.

use crate::app_state::AppState;
use crate::commands::optimize::{optimize_pdf, run_optimize_dry_run, EstimateOptions};
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineEdge, PipelineNode};
use crate::pipeline::executor::run_pipeline;
use crate::pipeline::run_outputs::RunOutputs;
use crate::util::progress::ProgressReporter;
use sqlx::sqlite::SqlitePoolOptions;
use std::collections::BTreeSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/pdfs/sample.pdf"
);
/// `-` and the 36 characters of the UUID at the end of a run folder name.
const UUID_END: usize = 37;

/// A target folder, a work folder and an `AppState` that uses it.
struct Setup {
    out: TempDir,
    work: TempDir,
    state: AppState,
}

fn setup() -> Setup {
    let work = tempfile::tempdir().unwrap();
    let pool = SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    let state = AppState::new(pool).with_work_root(work.path().to_path_buf());
    Setup {
        out: tempfile::tempdir().unwrap(),
        work,
        state,
    }
}

/// `<label>/<file>` for each file under `work`: the run folder name without
/// its `-<uuid>` end, then the path in that folder. A name that starts with
/// a dot is the temp file of an atomic write in progress and is left out.
fn stage_files(work: &Path) -> BTreeSet<String> {
    walkdir::WalkDir::new(work)
        .min_depth(2)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| staged_name(work, entry.path()))
        .collect()
}

fn staged_name(work: &Path, file: &Path) -> String {
    let relative = file.strip_prefix(work).unwrap().to_string_lossy();
    let (folder, rest) = relative.split_once('\\').unwrap();
    let label = &folder[..folder.len() - UUID_END];
    format!("{label}/{}", rest.replace('\\', "/"))
}

/// Runs `run` to its end. Returns its outcome and every stage file that was
/// in `work` before a step of the run.
async fn watched<T>(work: &Path, run: impl Future<Output = T>) -> (T, BTreeSet<String>) {
    let mut run = std::pin::pin!(run);
    let mut seen = BTreeSet::new();
    let outcome = std::future::poll_fn(|context| {
        seen.extend(stage_files(work));
        run.as_mut().poll(context)
    })
    .await;
    (outcome, seen)
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_string()).collect()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn node(id: &str, kind: NodeKind) -> PipelineNode {
    PipelineNode {
        id: id.into(),
        kind,
    }
}

/// A pipeline that runs `nodes` one after the other.
fn chain(nodes: Vec<PipelineNode>) -> Pipeline {
    let edges = nodes
        .windows(2)
        .map(|pair| PipelineEdge {
            from: pair[0].id.clone(),
            to: pair[1].id.clone(),
        })
        .collect();
    Pipeline { nodes, edges }
}

fn open(paths: &[&str]) -> PipelineNode {
    let paths = paths.iter().map(|path| (*path).to_string()).collect();
    node("open", NodeKind::OpenFile { paths })
}

fn rotate() -> PipelineNode {
    let rotations = vec![[1, 90]];
    node("rotate", NodeKind::OrganizeRotate { rotations })
}

fn crop() -> PipelineNode {
    let kind = serde_json::from_value(serde_json::json!({
        "type": "crop",
        "bbox": [10.0, 10.0, 200.0, 200.0],
        "auto_detect": false,
        "apply_to_all_pages": true,
        "page_index": 0,
    }))
    .unwrap();
    node("crop", kind)
}

fn reporter() -> ProgressReporter {
    let (sender, _receiver) = tokio::sync::mpsc::channel(64);
    ProgressReporter::new("stage-location".into(), sender)
}

async fn run(s: &Setup, pipeline: &Pipeline) -> (Vec<PathBuf>, BTreeSet<String>) {
    let reporter = reporter();
    let (token, outputs) = (CancellationToken::new(), RunOutputs::new(pipeline, &[]));
    let running = run_pipeline(&s.state, pipeline, &[], &reporter, token, &outputs);
    let (outcome, seen) = watched(s.work.path(), running).await;
    (outcome.unwrap(), seen)
}

fn strip_metadata_only() -> serde_json::Value {
    serde_json::json!({
        "linearize": false,
        "remove_unused": false,
        "subset_fonts": false,
        "object_streams": false,
        "strip_metadata": true,
        "flatten_annotations": false,
        "remove_form_data": false,
        "make_searchable_ocr": null,
        "convert_pdfa": null,
    })
}

/// Behaviour: Optimize writes its stage file into a run folder of the app
/// work folder, puts the result at the output, and removes the folder.
/// Inputs: sample.pdf, the option "strip metadata" only (a lopdf stage).
/// Expected: the stage file is `optimize-<uuid>/strip.pdf` in the work
/// folder; after the run the work folder is empty and the output exists.
/// Oracle: the exact set of stage files seen during the run.
#[tokio::test]
async fn optimize_writes_its_stage_file_into_the_work_folder() {
    let s = setup();
    let output = s.out.path().join("optimized.pdf");
    let mut args = strip_metadata_only();
    args["input"] = SAMPLE.into();
    args["output"] = text(&output).into();
    args["job_id"] = "stage-location".into();
    let args = serde_json::from_value(args).unwrap();

    let (outcome, seen) = watched(s.work.path(), optimize_pdf(&s.state, args)).await;

    outcome.unwrap();
    assert_eq!(seen, names(&["optimize/strip.pdf"]));
    assert_eq!(stage_files(s.work.path()), names(&[]));
    assert!(output.is_file(), "the output is written");
}

/// Behaviour: the size estimate of Optimize (a dry run) writes its stage
/// file into a run folder of the app work folder and removes the folder.
/// Inputs: sample.pdf, the option "strip metadata" only.
/// Expected: the stage file is `optimize-estimate-<uuid>/clean.pdf`; after
/// the run the work folder is empty.
/// Oracle: the exact set of stage files seen during the run.
#[tokio::test]
async fn optimize_estimate_writes_its_stage_file_into_the_work_folder() {
    let s = setup();
    let mut options = strip_metadata_only();
    options["ocr_dpi"] = serde_json::Value::Null;
    let options: EstimateOptions = serde_json::from_value(options).unwrap();

    let estimate = run_optimize_dry_run(&s.state, Path::new(SAMPLE), &options);
    let (outcome, seen) = watched(s.work.path(), estimate).await;

    outcome.unwrap();
    assert_eq!(seen, names(&["optimize-estimate/clean.pdf"]));
    assert_eq!(stage_files(s.work.path()), names(&[]));
}

/// Behaviour: every stage file of a Pipeline run is in one run folder of the
/// app work folder; a run that ends with Save removes the folder.
/// Inputs: sample.pdf through Rotate, Crop (a given box) and Save.
/// Expected: the stage files are `rotate_1_0.pdf` and `crop_2_0.pdf` in
/// `pipeline-<uuid>`; after the run the work folder is empty and the saved
/// file is in the target folder.
/// Oracle: the exact set of stage files seen during the run.
#[tokio::test]
async fn pipeline_writes_its_stage_files_into_the_work_folder() {
    let s = setup();
    let save = NodeKind::Save {
        dir: text(s.out.path()),
        name_template: "result".into(),
    };
    let pipeline = chain(vec![open(&[SAMPLE]), rotate(), crop(), node("save", save)]);

    let (results, seen) = run(&s, &pipeline).await;

    assert_eq!(
        seen,
        names(&["pipeline/rotate_1_0.pdf", "pipeline/crop_2_0.pdf"])
    );
    assert_eq!(stage_files(s.work.path()), names(&[]));
    assert_eq!(results, vec![s.out.path().join("result.pdf")]);
    assert!(results[0].is_file(), "the saved file is written");
}

/// Behaviour: the results of a Pipeline run with no Save node stay in a
/// result folder of the app work folder (the caller reads them after the
/// run); the other stage files of the run are removed.
/// Inputs: sample.pdf through Rotate and Crop, no Save.
/// Expected: the one result is `pipeline-result-<uuid>/crop_2_0.pdf`, and
/// it is the only file in the work folder after the run.
/// Oracle: the returned path and the exact content of the work folder.
#[tokio::test]
async fn pipeline_results_without_a_save_node_stay_in_a_result_folder() {
    let s = setup();
    let pipeline = chain(vec![open(&[SAMPLE]), rotate(), crop()]);

    let (results, _seen) = run(&s, &pipeline).await;

    let kept: Vec<String> = results
        .iter()
        .map(|result| staged_name(s.work.path(), result))
        .collect();
    assert_eq!(kept, vec!["pipeline-result/sample.pdf"]);
    assert_eq!(
        stage_files(s.work.path()),
        names(&["pipeline-result/sample.pdf"])
    );
}

/// Behaviour: two results with one file name in two stage folders both
/// stay; the second one does not replace the first one.
/// Inputs: sample.pdf two times through Split (page 1), no Save. Split
/// writes `sample_01.pdf` into one folder for each input.
/// Expected: both results stay, each under its own folder.
/// Oracle: the returned paths, in order.
#[tokio::test]
async fn pipeline_results_with_one_name_in_two_folders_both_stay() {
    let s = setup();
    let ranges = vec![[1, 1]];
    let split = node("split", NodeKind::Split { ranges });
    let pipeline = chain(vec![open(&[SAMPLE, SAMPLE]), split]);

    let (results, _seen) = run(&s, &pipeline).await;

    let kept: Vec<String> = results
        .iter()
        .map(|result| staged_name(s.work.path(), result))
        .collect();
    assert_eq!(
        kept,
        vec![
            "pipeline-result/sample_01.pdf",
            "pipeline-result/sample_01 (2).pdf"
        ]
    );
    assert!(results.iter().all(|result| result.is_file()));
}

/// Behaviour: a run whose results are all outside its folder makes no
/// result folder.
/// Inputs: a pipeline with only the OpenFile node.
/// Expected: the result is the opened file, and the work folder is empty.
/// Oracle: the returned path and the content of the work folder.
#[tokio::test]
async fn pipeline_with_no_stage_file_keeps_no_folder() {
    let s = setup();
    let pipeline = chain(vec![open(&[SAMPLE])]);

    let (results, seen) = run(&s, &pipeline).await;

    assert_eq!(results, vec![PathBuf::from(SAMPLE)]);
    assert_eq!(seen, names(&[]));
    assert_eq!(stage_files(s.work.path()), names(&[]));
}
