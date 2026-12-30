//! Plan 177 A6, controller call 2: the names of the results of a Pipeline
//! run. Before it, a result had the name of a stage file (`crop_2_0.pdf`),
//! and two results with one name left one file.
//!
//! Oracles: the text of the call ("the name comes from the original input and
//! goes through all steps with the file", "two results of one run with one
//! path get ` (2)`, ` (3)` before the extension") and the number of pages,
//! which tells the inputs apart. The tests call the bodies of the two run
//! commands and read the folder afterwards.
use crate::app_state::AppState;
use crate::commands::crop::CropOptions;
use crate::commands::locked_file_tests::export_options;
use crate::commands::optimize::OptimizeOptions;
use crate::commands::pipeline_run::{run_on_each, run_on_files, PipelineRunArgs};
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineEdge, PipelineNode, PipelineRunReport};
use crate::services::flatten::paper_tests::Paper;
use crate::services::pdf_guard::load_guarded;
use crate::sidecars::ghostscript::CompressOptions;
use crate::util::progress::{ProgressEvent, ProgressReporter, ProgressText};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const SIGNED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/signed/pyhanko-rsa.pdf"
);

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

    /// A PDF with `pages` pages. The name may start with a folder.
    fn paper(&self, name: &str, pages: usize) -> PathBuf {
        let path = self.at(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        Paper::new(pages).save(&path);
        path
    }

    fn save(&self, name_template: &str) -> NodeKind {
        save_in(&self.at("out"), name_template)
    }

    async fn run(&self, steps: Vec<NodeKind>, inputs: &[PathBuf]) -> PipelineRunReport {
        let args = PipelineRunArgs {
            pipeline: chain(steps),
            inputs: inputs.iter().map(|path| text(path)).collect(),
            job_id: "names".into(),
        };
        run_on_files(&self.state, &args, &reporter(), CancellationToken::new()).await
    }

    async fn run_folder(&self, steps: Vec<NodeKind>, inputs: &[PathBuf]) -> PipelineRunReport {
        let token = CancellationToken::new();
        run_on_each(&self.state, &chain(steps), inputs, &reporter(), token).await
    }

    /// Each file of the folder "out" with its number of pages, 0 for a file
    /// that is no PDF.
    fn out(&self) -> BTreeMap<String, usize> {
        pages_in(&self.at("out"))
    }
}

/// A directory junction (needs no special right).
fn junction(link: &Path, target: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(made.status.success(), "mklink /J {}", link.display());
}

fn pages_in(folder: &Path) -> BTreeMap<String, usize> {
    let entries = std::fs::read_dir(folder).into_iter().flatten();
    let paths = entries.map(|entry| entry.unwrap().path());
    let files = paths.filter(|path| path.is_file());
    files.map(|path| (name(&path), pages_of(&path))).collect()
}

fn pages_of(path: &Path) -> usize {
    load_guarded(path).map_or(0, |doc| doc.get_pages().len())
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn files<const N: usize>(expected: [(&str, usize); N]) -> BTreeMap<String, usize> {
    let owned = expected.map(|(name, pages)| (name.to_string(), pages));
    owned.into()
}

fn save_in(folder: &Path, name_template: &str) -> NodeKind {
    NodeKind::Save {
        dir: text(folder),
        name_template: name_template.into(),
    }
}

/// A step as the editor sends it.
fn step(value: Value) -> NodeKind {
    serde_json::from_value(value).unwrap()
}

fn rotate() -> NodeKind {
    step(json!({ "type": "organize_rotate", "rotations": [[1, 90]] }))
}

fn split(parts: Value) -> NodeKind {
    step(json!({ "type": "split", "ranges": parts }))
}

fn chain(steps: Vec<NodeKind>) -> Pipeline {
    let ids: Vec<String> = (0..steps.len()).map(|at| format!("step{at}")).collect();
    let edges = ids.windows(2).map(|pair| PipelineEdge {
        from: pair[0].clone(),
        to: pair[1].clone(),
    });
    Pipeline {
        edges: edges.collect(),
        nodes: ids
            .iter()
            .cloned()
            .zip(steps)
            .map(|(id, kind)| PipelineNode { id, kind })
            .collect(),
    }
}

fn reporter() -> ProgressReporter {
    let (sender, _receiver) = tokio::sync::mpsc::channel(64);
    ProgressReporter::new("names".into(), sender)
}

/// `files_written` of the report, as the front end gets it.
fn written(report: &PipelineRunReport) -> Value {
    serde_json::to_value(report).unwrap()["files_written"].clone()
}

#[track_caller]
fn assert_ok(report: &PipelineRunReport) {
    assert_eq!(report.failed, 0, "{:?}", report.errors);
}

/// The names of the results for the inputs `Zmluva č. 1.2.pdf` and `100% b.pdf`
/// (three pages each) after one step and a Save step with `{stem}`. There is
/// no arm for "each other step": a new step does not compile without a name.
fn names_after(kind: &NodeKind) -> &'static [&'static str] {
    const KEEP: &[&str] = &["100% b.pdf", "Zmluva č. 1.2.pdf"];
    match kind {
        NodeKind::Compress { .. }
        | NodeKind::Optimize { .. }
        | NodeKind::Unlock { .. }
        | NodeKind::ConvertImport { .. }
        | NodeKind::Extract { .. }
        | NodeKind::OrganizeRotate { .. }
        | NodeKind::OrganizeDelete { .. }
        | NodeKind::OrganizeReorder { .. }
        | NodeKind::OrganizeInsertBlank { .. }
        | NodeKind::Crop { .. }
        | NodeKind::Ocr { .. }
        | NodeKind::Save { .. }
        | NodeKind::OpenFile { .. } => KEEP,
        // This desk has no stamp, so the run stops before its first file.
        // `pipeline_stamp_tests` has the names.
        NodeKind::Stamp { .. } => &[],
        // A run with this step stops before its first file.
        NodeKind::Watermark { .. } => &[],
        NodeKind::Merge {} => &["Zmluva č. 1.2.pdf"],
        NodeKind::Split { .. } => &[
            "100% b_01.pdf",
            "100% b_02.pdf",
            "Zmluva č. 1.2_01.pdf",
            "Zmluva č. 1.2_02.pdf",
        ],
        NodeKind::Convert { .. } => &[
            "100% b-1.png",
            "100% b-2.png",
            "100% b-3.png",
            "Zmluva č. 1.2-1.png",
            "Zmluva č. 1.2-2.png",
            "Zmluva č. 1.2-3.png",
        ],
    }
}

/// Runs each step and Save for the two inputs, and compares the names.
async fn assert_names_after(steps: Vec<Value>) {
    let mut wrong = Vec::new();
    for value in steps {
        let desk = Desk::new();
        let inputs = [
            desk.paper("Zmluva č. 1.2.pdf", 3),
            desk.paper("100% b.pdf", 3),
        ];
        let kind = step(value.clone());
        let expected = names_after(&kind);
        let report = desk.run(vec![kind, desk.save("{stem}")], &inputs).await;
        let names: Vec<String> = desk.out().into_keys().collect();
        if names != expected {
            wrong.push(format!("{value}: {names:?} {:?}", report.errors));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Input: each step that needs no external program. Expected: `names_after`.
#[tokio::test]
async fn pipeline_outputs_have_the_names_of_their_inputs() {
    assert_names_after(vec![
        json!({ "type": "extract", "pages": [1, 2] }),
        json!({ "type": "organize_rotate", "rotations": [[1, 90]] }),
        json!({ "type": "organize_delete", "pages": [1] }),
        json!({ "type": "organize_reorder", "new_order": [3, 2, 1] }),
        json!({ "type": "organize_insert_blank", "after_page_index": 1, "width": 200.0, "height": 200.0 }),
        json!({ "type": "crop", "options": CropOptions::to([10.0, 10.0, 200.0, 200.0]) }),
        json!({ "type": "merge" }),
        json!({ "type": "split", "ranges": [[1, 1], [2, 3]] }),
    ])
    .await;
}

/// The same for the steps of the external programs.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real sidecars; --features sidecar-tests"
)]
async fn outputs_of_external_programs_have_the_names_of_their_inputs() {
    let optimize = OptimizeOptions {
        linearize: true,
        remove_unused: true,
        remove_metadata: crate::services::metadata::MetadataField::ALL.to_vec(),
        ..OptimizeOptions::default()
    };
    assert_names_after(vec![
        json!({ "type": "compress", "options": CompressOptions::default() }),
        json!({ "type": "optimize", "options": optimize }),
        json!({ "type": "unlock", "password": null }),
        json!({ "type": "convert", "options": export_options("png"), "out_dir": null }),
    ])
    .await;
}

/// Input: three files with 1, 2 and 3 pages, two of them with one name but
/// for its capitals, and templates that give them one name. Expected: three
/// files, each one whole, and the count of the report.
#[tokio::test]
async fn two_results_never_share_a_path() {
    let one_name = files([
        ("result.pdf", 1),
        ("result (2).pdf", 2),
        ("result (3).pdf", 3),
    ]);
    let table = [
        ("result", one_name.clone()),
        ("result.pdf", one_name),
        (
            "a.bak",
            files([("a.bak", 1), ("a (2).bak", 2), ("a (3).bak", 3)]),
        ),
        (
            "{stem}",
            files([("A.pdf", 1), ("a (2).pdf", 2), ("b.pdf", 3)]),
        ),
        (
            "{i}-{stem}",
            files([("0-A.pdf", 1), ("1-a.pdf", 2), ("2-b.pdf", 3)]),
        ),
    ];
    for (template, expected) in table {
        let desk = Desk::new();
        let inputs = [
            desk.paper("one/A.pdf", 1),
            desk.paper("two/a.pdf", 2),
            desk.paper("two/b.pdf", 3),
        ];

        let report = desk.run(vec![rotate(), desk.save(template)], &inputs).await;

        assert_ok(&report);
        assert_eq!(desk.out(), expected, "{template}");
        assert_eq!(written(&report), 3, "{template}");
    }
}

/// The same for a run over a folder, which is one run for each file.
#[tokio::test]
async fn a_folder_run_keeps_each_result() {
    let desk = Desk::new();
    let inputs = [desk.paper("in/a.pdf", 1), desk.paper("in/sub/A.pdf", 2)];

    let report = desk.run_folder(vec![desk.save("{stem}")], &inputs).await;

    assert_eq!(desk.out(), files([("a.pdf", 1), ("A (2).pdf", 2)]));
    assert_eq!(report.success, 2);
    assert_eq!(written(&report), 2);
}

/// Input: Save into the folder of the inputs, with the name of the input, and
/// one input chosen twice. Expected: no input changes.
#[tokio::test]
async fn a_result_never_lands_on_an_input() {
    let desk = Desk::new();
    let input = desk.paper("out/a.pdf", 2);
    let before = std::fs::read(&input).unwrap();

    let inputs = [input.clone(), input.clone()];
    let report = desk.run(vec![rotate(), desk.save("{stem}")], &inputs).await;

    assert_ok(&report);
    assert_eq!(std::fs::read(&input).unwrap(), before);
    assert_eq!(
        desk.out(),
        files([("a.pdf", 2), ("a (2).pdf", 2), ("a (3).pdf", 2)])
    );
    assert_eq!(written(&report), 2);
}

/// The files of an Open step are inputs of the run too.
#[tokio::test]
async fn a_result_never_lands_on_a_file_of_the_open_step() {
    let desk = Desk::new();
    let input = desk.paper("out/a.pdf", 2);
    let before = std::fs::read(&input).unwrap();
    let open = NodeKind::OpenFile {
        paths: vec![text(&input)],
    };

    let report = desk.run(vec![open, rotate(), desk.save("A")], &[]).await;

    assert_ok(&report);
    assert_eq!(std::fs::read(&input).unwrap(), before);
    assert_eq!(desk.out(), files([("a.pdf", 2), ("A (2).pdf", 2)]));
}

/// The false alarm: a file from before the run is replaced, as today.
#[tokio::test]
async fn a_file_from_before_the_run_is_replaced() {
    let desk = Desk::new();
    let input = desk.paper("a.pdf", 1);
    desk.paper("out/a.pdf", 5);

    let report = desk.run(vec![desk.save("{stem}")], &[input]).await;

    assert_ok(&report);
    assert_eq!(desk.out(), files([("a.pdf", 1)]));
}

/// Two folders that are one folder: the second Save step names it through a
/// junction.
#[tokio::test]
async fn a_junction_to_the_same_folder_is_the_same_path() {
    let desk = Desk::new();
    let input = desk.paper("a.pdf", 1);
    std::fs::create_dir(desk.at("out")).unwrap();
    junction(&desk.at("link"), &desk.at("out"));
    let through_link = save_in(&desk.at("link"), "{stem}");

    let report = desk
        .run(vec![desk.save("{stem}"), rotate(), through_link], &[input])
        .await;

    assert_ok(&report);
    assert_eq!(desk.out(), files([("a.pdf", 1), ("a (2).pdf", 1)]));
    assert_eq!(written(&report), 2);
}

/// A signed file from before the run stays, and the run says so.
#[tokio::test]
async fn a_signed_file_at_the_target_stays() {
    let desk = Desk::new();
    let input = desk.paper("a.pdf", 1);
    std::fs::create_dir(desk.at("out")).unwrap();
    std::fs::copy(SIGNED, desk.at("out/a.pdf")).unwrap();

    let report = desk.run(vec![desk.save("{stem}")], &[input]).await;

    let data = &report.errors[0].error.data;
    assert_eq!(*data, serde_json::json!({ "detail": "signed_file_kept" }));
    assert_eq!(
        std::fs::read(desk.at("out/a.pdf")).unwrap(),
        std::fs::read(SIGNED).unwrap()
    );
    assert_eq!(written(&report), 0);
}

/// Input: names that Windows does not take or that are long. Expected: a file
/// with the nearest name that it takes.
#[tokio::test]
async fn a_name_that_windows_refuses_still_gives_a_file() {
    let long = "ž".repeat(200);
    let table = [
        ("CON", "CON_.pdf".to_string()),
        ("nul.txt.old", "nul_.txt.old".to_string()),
        ("a:b?", "a_b_.pdf".to_string()),
        ("{stem}{stem}", format!("{}.pdf", "ž".repeat(236))),
    ];
    for (template, expected) in table {
        let desk = Desk::new();
        let input = desk.paper(&format!("{long}.pdf"), 1);

        let report = desk.run(vec![desk.save(template)], &[input]).await;

        assert_ok(&report);
        assert_eq!(desk.out(), files([(expected.as_str(), 1)]), "{template}");
    }
}

/// A run with no Save step keeps its results in the app work folder. They have
/// the names of the inputs too.
#[tokio::test]
async fn results_with_no_save_step_have_the_names_of_their_inputs() {
    let desk = Desk::new();
    let inputs = [desk.paper("one/a.pdf", 1), desk.paper("two/a.pdf", 2)];

    let report = desk.run(vec![rotate()], &inputs).await;

    let results: Vec<PathBuf> = report.output_paths.iter().map(PathBuf::from).collect();
    let found: Vec<(String, usize)> = results.iter().map(|p| (name(p), pages_of(p))).collect();
    assert_eq!(
        found,
        [("a.pdf".to_string(), 1), ("a (2).pdf".to_string(), 2)]
    );
    assert_eq!(written(&report), 2);
}

/// Input: a folder that is not named, one with no drive, and one whose place
/// holds a file. Expected: an error that names the folder, and no file.
#[tokio::test]
async fn an_output_folder_that_cannot_be_used_is_named() {
    let desk = Desk::new();
    let input = desk.paper("a.pdf", 1);
    let blocked = text(&desk.at("a.pdf/out"));
    for folder in ["", "out-177-a6", blocked.as_str()] {
        let save = save_in(Path::new(folder), "{stem}");

        let report = desk.run(vec![save], std::slice::from_ref(&input)).await;

        assert_eq!(report.errors[0].error.key, "output_folder", "{folder}");
        assert_eq!(report.errors[0].error.data["detail"], folder);
        assert_eq!(written(&report), 0, "{folder}");
        assert!(!Path::new("out-177-a6").exists());
    }
}

/// Input: a run over three files that the user cancels when the second one
/// starts. Expected: the first result stays and is counted, and the others are
/// not there.
#[tokio::test]
async fn a_cancel_between_two_files_keeps_and_counts_the_finished_one() {
    let desk = Desk::new();
    let inputs = [
        desk.paper("a.pdf", 1),
        desk.paper("b.pdf", 2),
        desk.paper("c.pdf", 3),
    ];
    let token = CancellationToken::new();
    // Room for one message: the run waits until the reader took it.
    let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
    let reporter = ProgressReporter::new("names".into(), sender);
    let pipeline = chain(vec![rotate(), desk.save("{stem}")]);

    let run = async {
        let report = run_on_each(&desk.state, &pipeline, &inputs, &reporter, token.clone()).await;
        drop(reporter);
        report
    };
    let user = async {
        let mut started = Vec::new();
        while let Some(event) = receiver.recv().await {
            let ProgressEvent::Progress {
                label: Some(ProgressText::File { step, .. }),
                ..
            } = event
            else {
                continue;
            };
            started.push(step);
            if step == 2 {
                token.cancel();
            }
        }
        started
    };
    let (report, started) = tokio::join!(run, user);

    // The run did not begin the third file.
    assert_eq!(started, [1, 2]);

    assert_eq!(desk.out(), files([("a.pdf", 1)]));
    assert_eq!(written(&report), 1);
    assert_eq!((report.success, report.failed), (1, 2));
}

/// The count is what is on the disk, not the length of a list: a run that
/// fails at its second file says that the first one is there.
#[tokio::test]
async fn a_failed_run_counts_the_files_that_are_there() {
    let desk = Desk::new();
    let inputs = [desk.paper("a.pdf", 1), desk.paper("b.pdf", 2)];
    std::fs::create_dir_all(desk.at("out/b.pdf")).unwrap();

    let report = desk.run(vec![desk.save("{stem}")], &inputs).await;

    assert_eq!(report.failed, 1);
    assert_eq!(desk.out(), files([("a.pdf", 1)]));
    assert_eq!(written(&report), 1);
}

/// Split into three parts, then Compress: the number stays.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real Ghostscript; --features sidecar-tests"
)]
async fn the_parts_of_a_split_keep_their_numbers_through_compress() {
    let desk = Desk::new();
    let input = desk.paper("Report.pdf", 6);
    let compress = json!({ "type": "compress", "options": CompressOptions::default() });
    let parts = split(json!([[1, 1], [2, 3], [4, 6]]));

    let steps = vec![parts, step(compress), desk.save("{stem}")];
    let report = desk.run(steps, &[input]).await;

    assert_ok(&report);
    let expected = [
        ("Report_01.pdf", 1),
        ("Report_02.pdf", 2),
        ("Report_03.pdf", 3),
    ];
    assert_eq!(desk.out(), files(expected));
}

/// Merge, then Export to pictures into a folder of the user: the first input
/// gives the name. The default template of Save names no picture `.pdf`.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real mutool; --features sidecar-tests"
)]
async fn the_pictures_of_a_merge_have_the_name_of_the_first_input() {
    let desk = Desk::new();
    let inputs = [desk.paper("first.pdf", 1), desk.paper("second.pdf", 1)];
    let options = export_options("png");
    let pictures =
        json!({ "type": "convert", "options": options, "out_dir": text(&desk.at("png")) });

    let steps = vec![
        NodeKind::Merge {},
        step(pictures),
        desk.save("{stem}_processed.pdf"),
    ];
    let report = desk.run(steps, &inputs).await;

    assert_ok(&report);
    let expected = files([("first-1.png", 0), ("first-2.png", 0)]);
    assert_eq!(pages_in(&desk.at("png")), expected);
    let expected = files([("first-1_processed.png", 0), ("first-2_processed.png", 0)]);
    assert_eq!(desk.out(), expected);
    assert_eq!(written(&report), 4);
}
