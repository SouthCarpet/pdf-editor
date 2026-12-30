//! Plan 177 A6, controller calls 25 and 26: a run that cannot do one of its
//! steps stops before its first file. The oracle is the folder of the user:
//! the step before the refused one saves a file there, so a run that started
//! leaves it.
use crate::app_state::AppState;
use crate::commands::optimize::{optimize_pdf, OptimizeArgs, OptimizeOptions};
use crate::commands::pipeline_run::{run_on_each, run_on_files, PipelineRunArgs};
use crate::error::AppError;
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineEdge, PipelineNode, PipelineRunReport};
use crate::services::flatten::paper_tests::Paper;
use crate::services::pdf_editor::{delete_pages, extract_pages, rotate_pages, split_pdf};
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

    /// Runs `pipeline` on one file.
    async fn run(&self, pipeline: Pipeline) -> PipelineRunReport {
        let args = PipelineRunArgs {
            pipeline,
            inputs: vec![self.paper("a.pdf").display().to_string()],
            job_id: "stop".into(),
        };
        run_on_files(&self.state, &args, &reporter(), CancellationToken::new()).await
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

fn rotate() -> Value {
    json!({ "type": "organize_rotate", "rotations": [[1, 90]] })
}

fn watermark() -> Value {
    json!({ "type": "watermark", "text": "DRAFT", "opacity": 0.4 })
}

#[tokio::test]
async fn a_run_with_a_watermark_step_stops_before_the_first_file() {
    let desk = Desk::new();
    let alone = vec![watermark()];
    let last = vec![desk.save(), watermark()];
    let middle = vec![desk.save(), watermark(), desk.save()];
    for steps in [alone, last, middle] {
        let report = desk.run(chain(steps)).await;

        assert_eq!(first_error(&report), "pipeline_watermark");
        assert_eq!(desk.saved(), Vec::<String>::new());
    }
}

/// Each step with an empty list, or with no option. In 1.1.0 it gave its files
/// back as they were and said that it was done.
fn each_step_with_nothing_to_do() -> Vec<(Value, &'static str)> {
    let list = |step: &str, name: &str| json!({ "type": step, name: [] });
    let optimize = |flatten_include_forms: bool| {
        let options = OptimizeOptions {
            flatten_include_forms,
            ..OptimizeOptions::default()
        };
        json!({ "type": "optimize", "options": options })
    };
    vec![
        (optimize(false), "pipeline_optimize_none"),
        // It says only how "Flatten annotations" works, and that is off.
        (optimize(true), "pipeline_optimize_none"),
        (list("split", "ranges"), "pipeline_split_none"),
        (list("extract", "pages"), "pipeline_extract_none"),
        (list("organize_rotate", "rotations"), "pipeline_rotate_none"),
        (list("organize_delete", "pages"), "pipeline_delete_none"),
        (
            list("organize_reorder", "new_order"),
            "pipeline_reorder_none",
        ),
    ]
}

/// Oracle: fix round 1, F5: "A Pipeline with such a step stops before the
/// first file with a sentence that names the step."
#[tokio::test]
async fn a_step_with_nothing_to_do_stops_before_the_first_file() {
    for (step, key) in each_step_with_nothing_to_do() {
        let desk = Desk::new();

        let report = desk.run(chain(vec![desk.save(), step, desk.save()])).await;

        assert_eq!(first_error(&report), key);
        assert_eq!(desk.saved(), Vec::<String>::new(), "{key}");
    }
}

/// The false alarm: one choice is enough, so the step does its work.
#[tokio::test]
async fn an_optimize_step_with_one_option_runs() {
    let desk = Desk::new();
    let options = OptimizeOptions {
        remove_form_data: true,
        ..OptimizeOptions::default()
    };
    let step = json!({ "type": "optimize", "options": options });

    let report = desk.run(chain(vec![step, desk.save()])).await;

    assert_eq!(report.errors, Vec::new());
    assert_eq!(desk.saved(), ["a.pdf"]);
}

/// The tools of the same steps. Rust refuses too, so no way to them says that
/// a run with nothing to do is done.
#[tokio::test]
async fn a_tool_with_nothing_to_do_writes_nothing() {
    let desk = Desk::new();
    let (input, output) = (desk.paper("a.pdf"), desk.at("result.pdf"));
    let args = OptimizeArgs {
        input: input.display().to_string(),
        output: output.display().to_string(),
        options: OptimizeOptions::default(),
        job_id: "nothing".into(),
    };
    let key = |error: anyhow::Error| AppError::from(error).key();
    let answers = [
        optimize_pdf(&desk.state, args).await.unwrap_err().key(),
        key(delete_pages(&input, &[], &output).unwrap_err()),
        key(rotate_pages(&input, &[], &output).unwrap_err()),
        key(extract_pages(&input, &[], &output).unwrap_err()),
        key(split_pdf(&input, &[], &desk.at("parts"), |_| Ok(())).unwrap_err()),
    ];

    let expected = [
        "optimize_nothing",
        "no_pages",
        "no_pages",
        "no_pages",
        "no_ranges",
    ];
    assert_eq!(answers, expected);
    assert!(!output.exists() && !desk.at("parts").exists());
}

#[tokio::test]
async fn a_circle_of_steps_stops_before_the_first_file() {
    let desk = Desk::new();
    let mut circle = chain(vec![desk.save(), rotate(), desk.save()]);
    circle.edges.push(PipelineEdge {
        from: "step2".into(),
        to: "step1".into(),
    });

    let report = desk.run(circle).await;

    assert_eq!(first_error(&report), "pipeline_loop");
    assert_eq!(desk.saved(), Vec::<String>::new());
}

/// `steps` with the lines of `lines`, as places in the list.
fn joined(steps: Vec<Value>, lines: &[(usize, usize)]) -> Pipeline {
    let mut pipeline = chain(steps);
    let id = |at: usize| format!("step{at}");
    let line = |(from, to): &(usize, usize)| PipelineEdge {
        from: id(*from),
        to: id(*to),
    };
    pipeline.edges = lines.iter().map(line).collect();
    pipeline
}

/// Controller call 37. Input: two and three parts, one of them a step with no
/// line. In 1.1.0 the parts worked on the same files: all first steps ran, then
/// all second ones. Expected: no file, and the error has a step of each part.
#[tokio::test]
async fn a_flow_in_two_parts_stops_before_the_first_file() {
    let desk = Desk::new();
    let delete = || json!({ "type": "organize_delete", "pages": [1] });
    let open = json!({ "type": "open_file", "paths": [desk.paper("b.pdf")] });
    let cases = [
        (
            joined(
                vec![rotate(), desk.save(), delete(), desk.save()],
                &[(0, 1), (2, 3)],
            ),
            vec!["organize_rotate", "organize_delete"],
        ),
        (
            joined(vec![rotate(), desk.save(), delete()], &[(0, 1)]),
            vec!["organize_rotate", "organize_delete"],
        ),
        (
            joined(vec![open, rotate(), desk.save()], &[(1, 2)]),
            vec!["open_file", "organize_rotate"],
        ),
        (
            joined(vec![desk.save(), delete(), rotate()], &[]),
            vec!["save", "organize_delete", "organize_rotate"],
        ),
    ];
    for (pipeline, steps) in cases {
        let report = desk.run(pipeline).await;

        assert_eq!(first_error(&report), "pipeline_parts", "{steps:?}");
        assert_eq!(report.errors[0].error.data, json!({ "steps": steps }));
        assert_eq!(desk.saved(), Vec::<String>::new(), "{steps:?}");
    }
}

/// The place of the first step of a line, and of its second one.
type Line = (usize, usize);

/// The false alarms of call 37: the lines join all steps, in any direction.
#[tokio::test]
async fn a_flow_whose_steps_are_all_connected_runs() {
    let turn = || json!({ "type": "organize_rotate", "rotations": [[1, 90]] });
    let shapes: [(&str, usize, &[Line]); 5] = [
        ("one step", 0, &[]),
        ("a chain", 1, &[(0, 1)]),
        (
            "a split that comes together",
            3,
            &[(0, 1), (0, 2), (1, 3), (2, 3)],
        ),
        ("two starts and one end", 2, &[(0, 2), (1, 2)]),
        ("the lines in another order", 3, &[(2, 3), (0, 1), (1, 2)]),
    ];
    for (name, turns, lines) in shapes {
        let desk = Desk::new();
        let mut steps: Vec<Value> = (0..turns).map(|_| turn()).collect();
        steps.push(desk.save());

        let report = desk.run(joined(steps, lines)).await;

        assert_eq!(report.errors, Vec::new(), "{name}");
        assert_eq!(desk.saved(), ["a.pdf"], "{name}");
    }
    let desk = Desk::new();
    let two_ends = vec![turn(), desk.save(), desk.save()];
    let report = desk.run(joined(two_ends, &[(0, 1), (0, 2)])).await;
    assert_eq!((report.errors.len(), report.files_written), (0, 2));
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
