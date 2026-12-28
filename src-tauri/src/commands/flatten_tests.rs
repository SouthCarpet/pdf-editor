//! "Save to send" with the real mutool. Oracles: the section "What flattening
//! does" and the controller calls 12, 13, 31 and 32 of plan 177 A5; ISO
//! 32000-1, 12.5.3 (annotation flags) and 12.7.4 (field values). The counts of
//! a test are the items that the test puts into the file.
//!
//! The tests in the parts `looks` and `files` use `Desk` of this file.
use super::*;
use crate::services::drawn_file::DrawnFile;
use crate::services::flatten::paper_tests::{set_all, Paper};
use crate::services::flatten::{ItemCount, ItemKind, NoteText};
use crate::services::pdf_guard::load_guarded;
use image::RgbaImage;
use lopdf::{dictionary, Document, Object};
use sqlx::sqlite::SqlitePoolOptions;
use std::fs;
use tempfile::TempDir;

/// A test that is not run where the sidecars are empty files.
macro_rules! mutool_test {
    (async fn $name:ident() $body:block) => {
        #[tokio::test]
        #[cfg_attr(
            not(feature = "sidecar-tests"),
            ignore = "needs the real mutool; --features sidecar-tests"
        )]
        async fn $name() $body
    };
}

#[path = "flatten_tests/files_tests.rs"]
mod files;
#[path = "flatten_tests/groups_tests.rs"]
mod groups;
#[path = "flatten_tests/looks_tests.rs"]
mod looks;

const JOB: &str = "test-job";
const BOX: [i64; 4] = [40, 60, 240, 80];
const RED: &str = "1 0 0 rg 0 0 100 50 re f";
const RED_PIXEL: [u8; 3] = [255, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];
const NO_FILES: [String; 0] = [];

struct Desk {
    files: TempDir,
    work: TempDir,
    state: AppState,
}

impl Desk {
    fn new() -> Self {
        let work = tempfile::tempdir().unwrap();
        let pool = SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        Self {
            files: tempfile::tempdir().unwrap(),
            state: AppState::new(pool).with_work_root(work.path().to_path_buf()),
            work,
        }
    }

    fn with(paper: Paper) -> Self {
        let desk = Self::new();
        paper.save(&desk.document());
        desk
    }

    fn document(&self) -> PathBuf {
        self.files.path().join("document.pdf")
    }

    fn args(&self) -> FlatCopyArgs {
        let document = self.document().display().to_string();
        FlatCopyArgs {
            input: document.clone(),
            source: document,
            without_notes: false,
            signature_may_go: false,
            job_id: JOB.into(),
        }
    }

    async fn make(&self, args: FlatCopyArgs) -> AppResult<FlatCopy> {
        make_flat_copy(&self.state, args, |_| {}).await
    }

    async fn copy(&self) -> FlatCopy {
        self.make(self.args()).await.expect("a copy")
    }

    /// Runs `change` on the file that mutool wrote, before the app reads it.
    async fn with_a_fault(&self, change: impl Fn(&mut Document) + Send + Sync) -> AppError {
        let work = self.work.path().to_path_buf();
        let fault = move |stage| {
            if stage == FlatCopyStage::Checking {
                let baked = work_file(&work, "baked.pdf");
                let mut doc = load_guarded(&baked).unwrap();
                change(&mut doc);
                doc.save(&baked).unwrap();
            }
        };
        let result = make_flat_copy(&self.state, self.args(), fault).await;
        result.expect_err("no copy")
    }

    fn work_files(&self) -> Vec<String> {
        let entries = fs::read_dir(self.work.path()).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        names.collect()
    }

    /// Page `page` (from 0) of `file`, 144 dpi.
    async fn picture(&self, file: &Path, page: u32) -> RgbaImage {
        let png = self.files.path().join("page.png");
        let mupdf = &self.state.mupdf;
        mupdf
            .render_page_to_png(&DrawnFile::as_it_is(file), page, &png, 144, None)
            .await
            .unwrap();
        image::open(png).unwrap().into_rgba8()
    }

    async fn picture_of_copy(&self, copy: &FlatCopy) -> RgbaImage {
        self.picture(Path::new(&copy.path), 0).await
    }
}

/// The file `name` of the run that has its folder in `work`.
fn work_file(work: &Path, name: &str) -> PathBuf {
    let files = walkdir::WalkDir::new(work).into_iter().flatten();
    let mut files = files.filter(|entry| entry.file_name() == name);
    files.next().expect("the step before wrote it").into_path()
}

fn read(copy: &FlatCopy) -> Document {
    load_guarded(&copy.path).unwrap()
}

fn problem(error: AppError) -> FlattenProblem {
    match error {
        AppError::Flatten(problem) => problem,
        other => panic!("another error: {other}"),
    }
}

fn wrong(error: AppError) -> String {
    match problem(error) {
        FlattenProblem::CopyWrong { detail } => detail,
        other => panic!("another problem: {other}"),
    }
}

/// `Subtype` of each annotation that the copy still has.
fn annotations(doc: &Document) -> Vec<String> {
    let mut left = Vec::new();
    for page in doc.get_pages().into_values() {
        let Ok(entries) = doc.get_dictionary(page).unwrap().get(b"Annots") else {
            continue;
        };
        for entry in doc.dereference(entries).unwrap().1.as_array().unwrap() {
            let annotation = doc.dereference(entry).unwrap().1.as_dict().unwrap();
            let subtype = annotation.get(b"Subtype").unwrap().as_name().unwrap();
            left.push(String::from_utf8_lossy(subtype).into_owned());
        }
    }
    left
}

/// Every string and every stream of the file, as one text.
fn all_bytes(doc: &Document) -> String {
    fn collect(object: &Object, out: &mut Vec<u8>) {
        match object {
            Object::String(text, _) => out.extend(text),
            Object::Array(values) => values.iter().for_each(|value| collect(value, out)),
            Object::Dictionary(entries) => {
                entries.iter().for_each(|(_, value)| collect(value, out))
            }
            Object::Stream(stream) => {
                out.extend(stream.get_plain_content().unwrap_or_default());
                let entries = stream.dict.iter();
                entries.for_each(|(_, value)| collect(value, out));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let objects = doc.objects.values();
    objects.for_each(|object| collect(object, &mut out));
    String::from_utf8_lossy(&out).into_owned()
}

/// The largest difference of one colour part, and the share of the parts
/// that differ by more than 8 of 255.
fn difference(before: &RgbaImage, after: &RgbaImage) -> (u8, f64) {
    assert_eq!(before.dimensions(), after.dimensions());
    let parts = before.as_raw().iter().zip(after.as_raw());
    let steps: Vec<u8> = parts.map(|(a, b)| a.abs_diff(*b)).collect();
    let many = steps.iter().filter(|step| **step > 8).count();
    let largest = steps.iter().max().unwrap();
    (*largest, many as f64 / steps.len() as f64)
}

/// The colour at a point of a page of 300 x 200 points, from its lower left
/// corner, for a page that is not turned.
fn colour_at(picture: &RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let pixel = picture.get_pixel(x * 2, picture.height() - 1 - y * 2);
    [pixel[0], pixel[1], pixel[2]]
}

fn fixture(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    folder.join(name)
}

// ---- the list ----

/// Two pages with each kind of item that the list names.
fn paper_with_everything() -> Paper {
    let mut paper = Paper::new(2);
    let layers = paper.layers(&[false, true]);
    let look = paper.look(100, 50, RED);
    let highlight = dictionary! {
        "QuadPoints" => [10, 180, 60, 180, 10, 170, 60, 170].map(Object::from).to_vec(),
        "C" => vec![1.into(), 1.into(), 0.into()],
    };
    let mut remark = highlight.clone();
    remark.set("Contents", lopdf::text_string("Prosím, opraviť"));
    paper.item(0, "Highlight", [10, 170, 60, 180], highlight);
    paper.item(1, "Highlight", [10, 170, 60, 180], remark);
    let text = lopdf::text_string("Zavolať klientovi");
    let keys = dictionary! { "Contents" => text };
    let note = paper.item(0, "Text", [200, 150, 220, 170], keys);
    let keys = dictionary! { "Parent" => note };
    paper.item(0, "Popup", [200, 100, 290, 140], keys);

    let shown = || dictionary! { "AP" => look.clone() };
    paper.item(0, "Stamp", [100, 100, 150, 125], shown());
    let quiet = paper.item(0, "Stamp", [160, 100, 190, 115], shown());
    paper.set(quiet, "F", 0);
    let hidden = paper.item(0, "Stamp", [10, 100, 50, 120], shown());
    paper.set(hidden, "F", 2);
    let only_print = paper.item(0, "Stamp", [10, 130, 50, 150], shown());
    paper.set(only_print, "F", 4 + 32);
    let in_layer = paper.item(1, "Stamp", [100, 100, 150, 125], shown());
    paper.set(in_layer, "OC", layers[1]);
    paper.item(1, "3D", [10, 20, 50, 40], dictionary! {});
    paper.item(1, "Sketch", [60, 20, 90, 40], shown());
    let mut attached = shown();
    let file = Object::string_literal("a.txt");
    attached.set("FS", dictionary! { "Type" => "Filespec", "F" => file });
    paper.item(1, "FileAttachment", [200, 20, 210, 30], attached);
    for page in [0, 0, 1] {
        let address = Object::string_literal("https://example.org");
        let action = dictionary! { "S" => "URI", "URI" => address };
        paper.item(page, "Link", [10, 5, 60, 20], dictionary! { "A" => action });
    }
    paper.entry(1, Object::Integer(7));
    add_fields(&mut paper);
    paper
}

/// A text field, an empty signature field and a choice of two buttons.
fn add_fields(paper: &mut Paper) {
    paper.text(0, "name", BOX, "Ľubica");
    paper.field(0, "place", [40, 30, 140, 50], dictionary! { "FT" => "Sig" });
    let choice = paper.doc.add_object(dictionary! {
        "FT" => "Btn", "Ff" => 1 << 15, "T" => lopdf::text_string("choice"), "V" => "A",
    });
    let dot = paper.drawing(100, 50, RED, dictionary! {});
    for (state, x) in [("A", 200), ("Off", 220)] {
        let states = dictionary! { "N" => dictionary! { "A" => dot } };
        let keys = dictionary! { "Parent" => choice, "AP" => states, "AS" => state, "FT" => "Btn" };
        paper.item(0, "Widget", [x, 30, x + 10, 40], keys);
    }
    paper.form.set("NeedAppearances", true);
}

fn counted(kind: ItemKind, count: u32) -> ItemCount {
    ItemCount { kind, count }
}

fn note(page: u32, text: &str) -> NoteText {
    NoteText {
        page,
        text: text.into(),
    }
}

mutool_test! {
    async fn flatten_report_counts_exact() {
        let desk = Desk::with(paper_with_everything());
        let copy = desk.copy().await;
        let expected = FlattenReport {
            items: vec![
                counted(ItemKind::Highlight, 2),
                counted(ItemKind::Stamp, 3),
                counted(ItemKind::Note, 1),
                counted(ItemKind::AttachedFile, 1),
                counted(ItemKind::Other, 1),
            ],
            form_fields: 2,
            links: 3,
            layers: 2,
            hidden_layers: 1,
            notes: vec![note(1, "Zavolať klientovi"), note(2, "Prosím, opraviť")],
            notes_left_out: 0,
            hidden_items: 2,
            // The 3D item with no picture, and the 7.
            empty_items: 2,
            prints_now: 1,
            signatures: 0,
            empty_signature_fields: 1,
            attached_files: 1,
            cut_fields: vec![],
        };
        assert_eq!(copy.report, expected);
        let doc = read(&copy);
        assert_eq!(annotations(&doc), ["Link", "Link", "Link"]);
        assert!(!doc.catalog().unwrap().has(b"AcroForm"));
    }
}

mutool_test! {
    async fn a_document_with_no_item_looks_the_same_and_the_list_is_empty() {
        let desk = Desk::with(Paper::new(1));
        let copy = desk.copy().await;
        assert_eq!(copy.report, FlattenReport::default());
        let before = desk.picture(&desk.document(), 0).await;
        let after = desk.picture_of_copy(&copy).await;
        assert_eq!(difference(&before, &after).0, 0);
    }
}

mutool_test! {
    async fn an_item_that_mutool_did_not_draw_is_not_counted() {
        // Nobody can see this item, before and after: it has no picture.
        let mut paper = Paper::new(1);
        paper.item(0, "3D", [10, 100, 50, 120], dictionary! {});
        let copy = Desk::with(paper).copy().await;
        assert_eq!(copy.report.items, []);
        assert_eq!(copy.report.empty_items, 1);
    }
}

mutool_test! {
    async fn notes_that_the_user_leaves_out_are_not_in_the_copy() {
        let mut paper = Paper::new(1);
        let look = paper.look(100, 50, RED);
        let text = Object::string_literal("inside");
        let keys = dictionary! { "AP" => look, "Contents" => text };
        paper.item(0, "Text", [100, 100, 120, 120], keys);
        let desk = Desk::with(paper);
        let args = FlatCopyArgs { without_notes: true, ..desk.args() };
        let copy = desk.make(args).await.unwrap();
        assert_eq!((copy.report.notes_left_out, copy.report.notes.len()), (1, 0));
        let picture = desk.picture_of_copy(&copy).await;
        assert_eq!(colour_at(&picture, 110, 110), WHITE);
    }
}

mutool_test! {
    async fn a_field_that_is_too_small_is_in_the_list() {
        let mut paper = Paper::new(1);
        paper.text(0, "short", [40, 60, 70, 80], "a text that needs much more room");
        paper.text(0, "fits", [40, 100, 240, 120], "ok");
        let copy = Desk::with(paper).copy().await;
        assert_eq!(copy.report.cut_fields, ["short"]);
    }
}
