//! Plan 177 A6, controller call 26: the Stamp step of the Pipeline. Oracles:
//! the text of the call, the table of states in the brief of part P, and
//! `stamp_pages`, which the step must call. The tests run the bodies of the
//! two run commands and read the files in the folder of the user.
use crate::app_state::AppState;
use crate::commands::pipeline_run::{run_on_each, run_on_files, PipelineRunArgs};
use crate::commands::signatures::{add_for_test, SignatureKind};
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineEdge, PipelineNode, PipelineRunReport};
use crate::services::flatten::paper_tests::Paper;
use crate::services::pdf_guard::load_guarded;
use crate::services::stamp_pages::{stamp_pages, StampPlace};
use crate::util::progress::{ProgressEvent, ProgressReporter, ProgressText};
use lopdf::{dictionary, Document, Object, Stream};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");

struct Desk {
    files: TempDir,
    state: AppState,
    /// The stamp that most tests use.
    stamp: String,
}

/// A PNG of one colour that is half transparent.
fn png(red: u8) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(40, 20, image::Rgba([red, 0, 90, 120]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

impl Desk {
    fn new() -> Self {
        let files = tempfile::tempdir().unwrap();
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        let work = files.path().join("work");
        std::fs::create_dir(&work).unwrap();
        let state = AppState::new(pool).with_work_root(work);
        state.set_library(files.path().join("library"));
        let stamp = add_for_test(&files.path().join("library"), &png(1), SignatureKind::Stamp);
        Self {
            files,
            state,
            stamp,
        }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    fn picture(&self, id: &str) -> PathBuf {
        self.at("library").join(format!("{id}.png"))
    }

    fn paper(&self, name: &str, pages: usize) -> PathBuf {
        let path = self.at(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        Paper::new(pages).save(&path);
        path
    }

    fn save(&self) -> Value {
        json!({ "type": "save", "dir": self.at("out"), "name_template": "{stem}" })
    }

    async fn run(&self, steps: Vec<Value>, inputs: &[PathBuf]) -> PipelineRunReport {
        let args = PipelineRunArgs {
            pipeline: chain(steps),
            inputs: inputs.iter().map(|p| p.display().to_string()).collect(),
            job_id: "stamp".into(),
        };
        run_on_files(&self.state, &args, &reporter(), CancellationToken::new()).await
    }

    /// One Stamp step and Save over one file.
    async fn stamped(&self, options: Value, input: &Path) -> Document {
        let steps = vec![stamp(&options), self.save()];
        let report = self.run(steps, &[input.to_path_buf()]).await;
        assert_eq!(report.errors, Vec::new());
        load_guarded(Path::new(&report.output_paths[0])).unwrap()
    }

    fn options(&self, pages: &str) -> Value {
        json!({ "stamp": self.stamp, "spot": "middle", "width": 0.5, "opacity": 0.5, "pages": pages })
    }

    /// The names in the folder of the user, sorted.
    fn saved(&self) -> Vec<String> {
        let entries = std::fs::read_dir(self.at("out")).into_iter().flatten();
        let names = entries.map(|entry| entry.unwrap().file_name());
        let mut names: Vec<String> = names.map(|n| n.to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }
}

fn stamp(options: &Value) -> Value {
    json!({ "type": "stamp", "options": options })
}

fn chain(steps: Vec<Value>) -> Pipeline {
    let kinds = steps
        .into_iter()
        .map(|s| serde_json::from_value(s).unwrap());
    let node = |(at, kind): (usize, NodeKind)| PipelineNode {
        id: format!("step{at}"),
        kind,
    };
    let nodes: Vec<PipelineNode> = kinds.enumerate().map(node).collect();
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
    ProgressReporter::new("stamp".into(), sender)
}

/// The number of pictures that each page draws.
fn stamps_of(doc: &Document) -> Vec<usize> {
    let count = |page| {
        let content = lopdf::content::Content::decode(&doc.get_page_content(page)).unwrap();
        let draws = content.operations.iter().filter(|op| op.operator == "Do");
        draws.count()
    };
    doc.get_pages().into_values().map(count).collect()
}

fn page_contents(doc: &Document) -> Vec<Vec<u8>> {
    let pages = doc.get_pages().into_values();
    pages.map(|page| doc.get_page_content(page)).collect()
}

/// Each stamp that must stop a run: its id and the key of the answer.
fn bad_stamps(desk: &Desk) -> Vec<(String, &'static str)> {
    let library = desk.at("library");
    let signature = add_for_test(&library, &png(2), SignatureKind::Signature);
    let damaged = add_for_test(&library, &png(3), SignatureKind::Stamp);
    std::fs::write(desk.picture(&damaged), b"\x89PNG\r\n\x1a\n and no picture").unwrap();
    let no_file = add_for_test(&library, &png(4), SignatureKind::Stamp);
    std::fs::remove_file(desk.picture(&no_file)).unwrap();
    // Real pictures outside the index: a path must not reach them.
    std::fs::write(desk.at("other.png"), png(5)).unwrap();
    std::fs::write(library.join("loose.png"), png(6)).unwrap();
    let outside = desk.at("other").display().to_string();
    let mut cases = vec![
        (String::new(), "pipeline_stamp_none"),
        ("1700000000000-gone".into(), "pipeline_stamp_gone"),
        (signature, "pipeline_stamp_gone"),
        (damaged, "pipeline_stamp_damaged"),
        (no_file, "pipeline_stamp_damaged"),
        ("loose".into(), "pipeline_stamp_gone"),
        ("../other".into(), "pipeline_stamp_gone"),
        ("..\\other".into(), "pipeline_stamp_gone"),
        (format!("./{}", desk.stamp), "pipeline_stamp_gone"),
    ];
    cases.push((outside, "pipeline_stamp_gone"));
    cases
}

/// The step before the bad one saves a file, so a run that started leaves it.
/// A good Stamp step stands first: a run checks each of them.
#[tokio::test]
async fn stamp_step_with_a_missing_stamp_stops_before_the_first_file() {
    let desk = Desk::new();
    let inputs = [desk.paper("a.pdf", 1), desk.paper("b.pdf", 1)];
    for (id, key) in bad_stamps(&desk) {
        let mut bad = desk.options("all");
        bad["stamp"] = json!(id);
        let steps = vec![stamp(&desk.options("all")), desk.save(), stamp(&bad)];

        let list = desk.run(steps.clone(), &inputs).await;
        let token = CancellationToken::new();
        let folder = run_on_each(&desk.state, &chain(steps), &inputs, &reporter(), token).await;

        assert_eq!(list.errors[0].error.key, key, "{id}");
        assert_eq!(folder.errors[0].error.key, key, "{id}");
        assert_eq!(folder.failed, 2, "{id}");
        assert_eq!(desk.saved(), Vec::<String>::new(), "{id}");
    }
}

/// `width` 0 has no size. No control of the app gives it.
#[tokio::test]
async fn stamp_step_with_an_impossible_number_stops_before_the_first_file() {
    let desk = Desk::new();
    let mut options = desk.options("all");
    options["width"] = json!(0.0);

    let report = desk
        .run(
            vec![desk.save(), stamp(&options)],
            &[desk.paper("a.pdf", 1)],
        )
        .await;

    assert_eq!(report.errors[0].error.key, "invalid_argument");
    assert_eq!(desk.saved(), Vec::<String>::new());
}

#[tokio::test]
async fn stamp_step_draws_on_the_first_the_last_or_all_pages() {
    let desk = Desk::new();
    let (three, one) = (desk.paper("three.pdf", 3), desk.paper("one.pdf", 1));
    for (pages, of_three, of_one) in [
        ("first", vec![1, 0, 0], vec![1]),
        ("last", vec![0, 0, 1], vec![1]),
        ("all", vec![1, 1, 1], vec![1]),
    ] {
        let doc = desk.stamped(desk.options(pages), &three).await;
        assert_eq!(stamps_of(&doc), of_three, "{pages} of 3");
        let doc = desk.stamped(desk.options(pages), &one).await;
        assert_eq!(stamps_of(&doc), of_one, "{pages} of 1");
    }
}

#[tokio::test]
async fn stamp_step_draws_on_each_of_300_pages() {
    let desk = Desk::new();
    let input = desk.paper("long.pdf", 300);

    let doc = desk.stamped(desk.options("all"), &input).await;

    assert_eq!(stamps_of(&doc), vec![1; 300]);
}

/// Two sizes of page, and one page that is turned.
fn mixed_pages(desk: &Desk) -> PathBuf {
    let mut paper = Paper::new(3);
    paper
        .page(1)
        .set("MediaBox", vec![0.into(), 0.into(), 800.into(), 500.into()]);
    paper.page(2).set("Rotate", 90);
    let path = desk.at("mixed.pdf");
    paper.save(&path);
    path
}

/// The oracle is the function of the panel, with the values of the step and
/// the angle 0. `stamp_pages_tests` proves the places of that function.
#[tokio::test]
async fn stamp_step_draws_what_the_panel_draws() {
    let desk = Desk::new();
    let input = mixed_pages(&desk);
    let direct = desk.at("direct.pdf");
    for (spot, width, opacity) in [
        ("top_left", 0.2_f32, 1.0_f32),
        ("top", 0.3, 0.9),
        ("top_right", 0.4, 0.8),
        ("left", 0.5, 0.7),
        ("middle", 0.6, 0.6),
        ("right", 0.7, 0.5),
        ("bottom_left", 0.8, 0.4),
        ("bottom", 0.9, 0.3),
        ("bottom_right", 1.0, 0.05),
    ] {
        let options = json!({
            "stamp": desk.stamp, "spot": spot, "width": width, "opacity": opacity, "pages": "all",
        });
        let place: StampPlace =
            serde_json::from_value(json!({ "spot": spot, "width": width, "angle": 0.0 })).unwrap();
        let picture = desk.picture(&desk.stamp);
        stamp_pages(&input, &direct, &picture, &place, None, opacity).unwrap();
        let expected = load_guarded(&direct).unwrap();

        let doc = desk.stamped(options, &input).await;

        assert_eq!(page_contents(&doc), page_contents(&expected), "{spot}");
        assert_eq!(opacities(&doc), vec![opacity], "{spot}");
    }
}

/// `/ca` of each graphics state in the file.
fn opacities(doc: &Document) -> Vec<f32> {
    let states = doc
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok());
    let values = states.filter_map(|state| state.get(b"ca").ok());
    values.map(|value| value.as_float().unwrap()).collect()
}

#[tokio::test]
async fn stamp_step_draws_the_stamp_with_the_id_of_the_preset() {
    let desk = Desk::new();
    let large = image::RgbaImage::from_pixel(70, 30, image::Rgba([9, 9, 9, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    large.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let second = add_for_test(
        &desk.at("library"),
        &bytes.into_inner(),
        SignatureKind::Stamp,
    );
    let mut options = desk.options("all");
    options["stamp"] = json!(second);

    let doc = desk.stamped(options, &desk.paper("a.pdf", 1)).await;

    let widths = |object: &Object| {
        let dict = &object.as_stream().ok()?.dict;
        dict.get(b"Width").ok()?.as_i64().ok()
    };
    assert!(doc.objects.values().filter_map(widths).any(|w| w == 70));
    assert!(!doc.objects.values().filter_map(widths).any(|w| w == 40));
}

#[tokio::test]
async fn two_stamp_steps_give_two_stamps() {
    let desk = Desk::new();
    let step = || stamp(&desk.options("first"));

    let report = desk
        .run(vec![step(), step(), desk.save()], &[desk.paper("a.pdf", 2)])
        .await;

    let doc = load_guarded(Path::new(&report.output_paths[0])).unwrap();
    assert_eq!(stamps_of(&doc), vec![2, 0]);
}

#[tokio::test]
async fn two_files_with_one_name_give_two_stamped_files() {
    let desk = Desk::new();
    let inputs = [desk.paper("one/a.pdf", 1), desk.paper("two/a.pdf", 2)];

    let report = desk
        .run(vec![stamp(&desk.options("all")), desk.save()], &inputs)
        .await;

    assert_eq!(report.errors, Vec::new());
    assert_eq!(desk.saved(), ["a (2).pdf", "a.pdf"]);
}

/// Save goes into the folder of the signed file, with its name.
#[tokio::test]
async fn stamp_step_leaves_a_signed_input_as_it_is_and_the_run_says_so() {
    let desk = Desk::new();
    let signed = desk.at("contract.pdf");
    std::fs::copy(format!("{FIXTURES}signed/pyhanko-rsa.pdf"), &signed).unwrap();
    let before = std::fs::read(&signed).unwrap();
    let save = json!({ "type": "save", "dir": desk.files.path(), "name_template": "{stem}" });
    let inputs = [signed.clone(), desk.paper("plain.pdf", 1)];

    let report = desk
        .run(vec![stamp(&desk.options("all")), save], &inputs)
        .await;

    assert_eq!(report.errors, Vec::new());
    assert!(std::fs::read(&signed).unwrap() == before);
    assert!(Path::new(&report.output_paths[0]).ends_with("contract (2).pdf"));
    assert_eq!(report.signed_inputs, 1);
}

/// Open and Save copy the file, so its signature still matches.
#[tokio::test]
async fn a_run_that_only_copies_says_nothing_about_a_signature() {
    let desk = Desk::new();
    let signed = PathBuf::from(format!("{FIXTURES}signed/pyhanko-rsa.pdf"));

    let report = desk.run(vec![desk.save()], &[signed]).await;

    assert_eq!((report.success, report.signed_inputs), (1, 0));
}

#[tokio::test]
async fn stamp_step_answers_for_a_locked_file_as_each_other_step() {
    let desk = Desk::new();
    let locked = PathBuf::from(format!("{FIXTURES}pdfs/password-open.pdf"));

    let report = desk
        .run(vec![stamp(&desk.options("all")), desk.save()], &[locked])
        .await;

    assert_eq!(report.errors[0].error.key, "password_required");
    assert_eq!(desk.saved(), Vec::<String>::new());
}

#[tokio::test]
async fn a_damaged_file_in_a_folder_stops_only_itself() {
    let desk = Desk::new();
    let damaged = desk.at("b.pdf");
    std::fs::write(&damaged, b"%PDF-1.7\nno objects").unwrap();
    let inputs = [
        desk.paper("a.pdf", 1),
        damaged.clone(),
        desk.paper("c.pdf", 1),
    ];
    let pipeline = chain(vec![stamp(&desk.options("all")), desk.save()]);

    let token = CancellationToken::new();
    let report = run_on_each(&desk.state, &pipeline, &inputs, &reporter(), token).await;

    assert_eq!((report.success, report.failed), (2, 1));
    assert_eq!(report.errors[0].input, damaged.display().to_string());
    assert_eq!(desk.saved(), ["a.pdf", "c.pdf"]);
}

/// Runs a folder of two files and calls `act` when the Stamp step of the first
/// file starts. The channel has room for one message, so the run waits.
async fn run_and(desk: &Desk, token: CancellationToken, act: impl Fn()) -> PipelineRunReport {
    let inputs = [desk.paper("a.pdf", 1), desk.paper("b.pdf", 1)];
    let pipeline = chain(vec![stamp(&desk.options("all")), desk.save()]);
    let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
    let reporter = ProgressReporter::new("stamp".into(), sender);
    let run = async {
        let report = run_on_each(&desk.state, &pipeline, &inputs, &reporter, token).await;
        drop(reporter);
        report
    };
    let user = async {
        while let Some(event) = receiver.recv().await {
            if let ProgressEvent::Progress {
                label: Some(ProgressText::PipelineNode { step: 1, .. }),
                ..
            } = event
            {
                act();
            }
        }
    };
    tokio::join!(run, user).0
}

#[tokio::test]
async fn a_stamp_that_goes_during_the_run_does_not_stop_it() {
    let desk = Desk::new();
    let library = desk.at("library");

    let report = run_and(&desk, CancellationToken::new(), || {
        let _ = std::fs::remove_dir_all(&library);
    })
    .await;

    assert_eq!(report.errors, Vec::new());
    assert_eq!(desk.saved(), ["a.pdf", "b.pdf"]);
}

#[tokio::test]
async fn a_cancel_during_the_stamp_step_leaves_no_result() {
    let desk = Desk::new();
    let token = CancellationToken::new();

    let report = run_and(&desk, token.clone(), || token.cancel()).await;

    assert_eq!(report.errors[0].error.key, "cancelled");
    assert_eq!(desk.saved(), Vec::<String>::new());
}

#[tokio::test]
async fn the_pictures_of_a_run_do_not_stay_in_the_work_folder() {
    let desk = Desk::new();
    let step = stamp(&desk.options("all"));

    desk.run(vec![step, desk.save()], &[desk.paper("a.pdf", 1)])
        .await;

    assert_eq!(std::fs::read_dir(desk.at("work")).unwrap().count(), 0);
}

/// `preservation` says that a Stamp step can take away the fast web view and
/// PDF/A, and nothing else. This file has each of the other things.
#[tokio::test]
async fn stamp_step_keeps_each_thing_that_has_no_warning() {
    let desk = Desk::new();
    let input = desk.at("full.pdf");
    let mut paper = Paper::new(1);
    paper.item(
        0,
        "Text",
        [10, 10, 30, 30],
        dictionary! { "Contents" => Object::string_literal("note") },
    );
    paper.text(0, "name", [40, 40, 90, 60], "Jana");
    let outline = paper
        .doc
        .add_object(dictionary! { "Title" => Object::string_literal("Part 1") });
    paper.catalog.set(
        "Outlines",
        dictionary! { "First" => outline, "Last" => outline, "Count" => 1 },
    );
    let font = paper
        .doc
        .add_object(Stream::new(dictionary! {}, b"font program".to_vec()));
    paper
        .catalog
        .set("KeptFont", dictionary! { "FontFile2" => font });
    paper.save(&input);

    let doc = desk.stamped(desk.options("all"), &input).await;

    let page = doc.get_pages()[&1];
    let catalog = doc.catalog().unwrap();
    assert!(doc.extract_text(&[1]).unwrap().contains("page"));
    assert_eq!(doc.get_page_annotations(page).unwrap().len(), 2);
    let form = doc.get_dict_in_dict(catalog, b"AcroForm").unwrap();
    assert_eq!(form.get(b"Fields").unwrap().as_array().unwrap().len(), 1);
    let outlines = doc.get_dict_in_dict(catalog, b"Outlines").unwrap();
    assert!(outlines.get(b"First").is_ok());
    let kept = doc.get_dict_in_dict(catalog, b"KeptFont").unwrap();
    let font = kept.get(b"FontFile2").unwrap().as_reference().unwrap();
    let program = doc.get_object(font).unwrap().as_stream().unwrap();
    assert_eq!(program.get_plain_content().unwrap(), b"font program");
}

/// The stamp is fine, and the step after it still stops the run.
#[tokio::test]
async fn a_watermark_step_after_a_stamp_step_stops_the_run() {
    let desk = Desk::new();
    let watermark = json!({ "type": "watermark", "text": "DRAFT", "opacity": 0.4 });
    let steps = vec![stamp(&desk.options("all")), desk.save(), watermark];

    let report = desk.run(steps, &[desk.paper("a.pdf", 1)]).await;

    assert_eq!(report.errors[0].error.key, "pipeline_watermark");
    assert_eq!(desk.saved(), Vec::<String>::new());
}
