//! Plan 177 A6, controller calls 25 and 26: a run that cannot do one of its
//! steps stops before its first file. The oracle is the folder of the user:
//! the step before the refused one saves a file there, so a run that started
//! leaves it.
use crate::app_state::AppState;
use crate::commands::pipeline_run::{run_on_each, run_on_files, PipelineRunArgs};
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineEdge, PipelineNode, PipelineRunReport};
use crate::services::flatten::paper_tests::Paper;
use crate::util::progress::ProgressReporter;
use serde_json::{json, Value};
use std::path::PathBuf;
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

struct Desk {
    files: TempDir,
    _work: TempDir,
    state: AppState,
}

impl Desk {
    fn new() -> Self {
        let work = tempfile::tempdir().unwrap();
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        Self {
            files: tempfile::tempdir().unwrap(),
            state: AppState::new(pool).with_work_root(work.path().to_path_buf()),
            _work: work,
        }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    fn paper(&self, name: &str) -> PathBuf {
        let path = self.at(name);
        Paper::new(1).save(&path);
        path
    }

    fn save(&self) -> Value {
        json!({ "type": "save", "dir": self.at("out"), "name_template": "{stem}.pdf" })
    }

    /// The names in the folder of the user.
    fn saved(&self) -> Vec<String> {
        let entries = std::fs::read_dir(self.at("out")).into_iter().flatten();
        let names = entries.map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned());
        names.collect()
    }
}

fn chain(steps: Vec<Value>) -> Pipeline {
    let kinds = steps
        .into_iter()
        .map(|step| serde_json::from_value(step).unwrap());
    let nodes: Vec<PipelineNode> = kinds
        .enumerate()
        .map(|(at, kind): (usize, NodeKind)| PipelineNode {
            id: format!("step{at}"),
            kind,
        })
        .collect();
    let edges = nodes.windows(2).map(|pair| PipelineEdge {
        from: pair[0].id.clone(),
        to: pair[1].id.clone(),
    });
    Pipeline {
        edges: edges.collect(),
        nodes,
    }
}

fn reporter() -> ProgressReporter {
    let (sender, _receiver) = tokio::sync::mpsc::channel(64);
    ProgressReporter::new("stop".into(), sender)
}

fn first_error(report: &PipelineRunReport) -> &str {
    &report.errors[0].error.key
}

fn watermark() -> Value {
    json!({ "type": "watermark", "text": "DRAFT", "opacity": 0.4 })
}

#[tokio::test]
async fn a_run_with_a_watermark_step_stops_before_the_first_file() {
    let desk = Desk::new();
    let args = PipelineRunArgs {
        pipeline: chain(vec![desk.save(), watermark()]),
        inputs: vec![desk.paper("a.pdf").display().to_string()],
        job_id: "stop".into(),
    };

    let report = run_on_files(&desk.state, &args, &reporter(), CancellationToken::new()).await;

    assert_eq!(first_error(&report), "pipeline_watermark");
    assert_eq!(desk.saved(), Vec::<String>::new());
}

#[tokio::test]
async fn a_folder_run_with_a_watermark_step_stops_before_the_first_file() {
    let desk = Desk::new();
    let pipeline = chain(vec![desk.save(), watermark()]);
    let inputs = [desk.paper("a.pdf"), desk.paper("b.pdf")];

    let token = CancellationToken::new();
    let report = run_on_each(&desk.state, &pipeline, &inputs, &reporter(), token).await;

    assert_eq!(first_error(&report), "pipeline_watermark");
    assert_eq!((report.success, desk.saved()), (0, vec![]));
}

/// The step does no work, so it can take nothing away.
#[test]
fn a_watermark_step_has_no_warning() {
    let save = json!({ "type": "save", "dir": "C:\\out", "name_template": "{stem}.pdf" });
    let pipeline = chain(vec![save.clone(), watermark(), save]);

    assert!(crate::pipeline::executor::preflight_warnings(&pipeline).is_empty());
}
