//! "Flatten annotations" of Optimize and of the Pipeline (plan 177 A6,
//! controller call 4), with the real mutool.
//!
//! Oracles: the words of the option ("Flatten annotations", "Include form
//! fields"), the copy of "Save to send", which has its own tests, and the
//! items that a test puts into its file.
use super::flatten::{flatten_for_tool, make_flat_copy, FlatCopyArgs};
use super::optimize::{estimate_optimize, optimize_pdf, EstimateMethod, OptimizeArgs};
use super::pipeline_run::{run_on_files, PipelineRunArgs};
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineEdge, PipelineNode};
use crate::services::drawn_file::DrawnFile;
use crate::services::flatten::paper_tests::Paper;
use crate::services::flatten::FlattenProblem;
use crate::services::pdf_guard::load_guarded;
use crate::util::progress::ProgressReporter;
use image::RgbaImage;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
const JOB: &str = "optimize";
const LINE: [i64; 4] = [40, 60, 240, 90];
const SQUARE: [i64; 4] = [40, 100, 60, 120];
const NO_LOOK: [i64; 4] = [100, 100, 140, 120];
const HIDDEN: [i64; 4] = [160, 100, 200, 120];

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

struct Desk {
    files: TempDir,
    work: TempDir,
    state: AppState,
}

impl Desk {
    fn with(document: &[u8]) -> Self {
        let work = tempfile::tempdir().unwrap();
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        let desk = Self {
            files: tempfile::tempdir().unwrap(),
            state: AppState::new(pool).with_work_root(work.path().to_path_buf()),
            work,
        };
        fs::write(desk.document(), document).unwrap();
        desk
    }

    fn at(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    fn document(&self) -> PathBuf {
        self.at("document.pdf")
    }

    /// Optimize with "Flatten annotations" as its only step.
    async fn optimize(&self, with_fields: bool) -> AppResult<PathBuf> {
        let output = self.at("optimized.pdf");
        let args = json!({
            "input": self.document(), "output": output, "job_id": JOB,
            "linearize": false, "remove_unused": false, "subset_fonts": false,
            "object_streams": false, "strip_metadata": false, "remove_form_data": false,
            "flatten_annotations": true, "flatten_include_forms": with_fields,
        });
        let args: OptimizeArgs = serde_json::from_value(args).unwrap();
        optimize_pdf(&self.state, args).await.map(|_| output)
    }

    /// The same step in a Pipeline, after `first`.
    async fn pipeline(&self, with_fields: bool, first: Vec<NodeKind>) -> Result<PathBuf, String> {
        let step = json!({
            "type": "optimize", "linearize": false, "remove_unused": false,
            "subset_fonts": false, "object_streams": false, "strip_metadata": false,
            "remove_form_data": false, "make_searchable_ocr": null, "convert_pdfa": null,
            "flatten_annotations": true, "flatten_include_forms": with_fields,
        });
        let save = json!({ "type": "save", "dir": self.at("out"), "name_template": "{stem}" });
        let last = [step, save].map(|step| serde_json::from_value(step).unwrap());
        let args = PipelineRunArgs {
            pipeline: chain(first.into_iter().chain(last)),
            inputs: vec![self.document().display().to_string()],
            job_id: JOB.into(),
        };
        let (sender, _receiver) = tokio::sync::mpsc::channel(64);
        let reporter = ProgressReporter::new(JOB.into(), sender);
        let report = run_on_files(&self.state, &args, &reporter, CancellationToken::new()).await;
        match report.errors.first() {
            Some(failed) => Err(failed.error.key.clone()),
            None => Ok(self.at("out/document.pdf")),
        }
    }

    async fn both(&self, with_fields: bool) -> [(&'static str, PathBuf); 2] {
        let optimized = self.optimize(with_fields).await.unwrap();
        let from_pipeline = self.pipeline(with_fields, Vec::new()).await.unwrap();
        [("Optimize", optimized), ("Pipeline", from_pipeline)]
    }

    async fn picture(&self, file: &Path) -> RgbaImage {
        let png = self.at("page.png");
        let file = DrawnFile::as_it_is(file);
        let mupdf = &self.state.mupdf;
        mupdf
            .render_page_to_png(&file, 0, &png, 144, None)
            .await
            .unwrap();
        image::open(png).unwrap().into_rgba8()
    }

    async fn picture_of_save_to_send(&self) -> RgbaImage {
        let document = self.document().display().to_string();
        let args = FlatCopyArgs {
            input: document.clone(),
            source: document,
            without_notes: false,
            signature_may_go: true,
            job_id: "send".into(),
        };
        let copy = make_flat_copy(&self.state, args, |_| {}).await.unwrap();
        let picture = self.picture(Path::new(&copy.path)).await;
        fs::remove_file(copy.path).unwrap();
        picture
    }

    fn work_files(&self) -> usize {
        fs::read_dir(self.work.path()).unwrap().count()
    }
}

fn chain(steps: impl Iterator<Item = NodeKind>) -> Pipeline {
    let named = steps.enumerate().map(|(at, kind)| PipelineNode {
        id: format!("step{at}"),
        kind,
    });
    let nodes: Vec<PipelineNode> = named.collect();
    let edges = nodes.windows(2).map(|pair| PipelineEdge {
        from: pair[0].id.clone(),
        to: pair[1].id.clone(),
    });
    Pipeline {
        edges: edges.collect(),
        nodes,
    }
}

fn saved(paper: Paper) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("paper.pdf");
    paper.save(&path);
    fs::read(path).unwrap()
}

/// The file that qpdf left half done: the flag of the Forms step, fields and
/// a rectangle with no look, a hidden item, an empty signature field and a
/// link.
fn mixed() -> Vec<u8> {
    let mut paper = Paper::new(1);
    paper.text(0, "line", LINE, "Ľúbi žltý kôň");
    let check = dictionary! { "FT" => "Btn", "V" => "Yes", "AS" => "Yes" };
    paper.field(0, "check", SQUARE, check);
    paper.field(
        0,
        "signature",
        [10, 10, 60, 30],
        dictionary! { "FT" => "Sig" },
    );
    let red = || vec![1.into(), 0.into(), 0.into()];
    paper.item(
        0,
        "Square",
        NO_LOOK,
        dictionary! { "C" => red(), "IC" => red() },
    );
    let look = paper.look(40, 20, "0 g 0 0 40 20 re f");
    paper.item(0, "Stamp", HIDDEN, dictionary! { "F" => 2, "AP" => look });
    let action =
        dictionary! { "S" => "URI", "URI" => Object::string_literal("https://example.com") };
    paper.item(
        0,
        "Link",
        [220, 100, 280, 120],
        dictionary! { "A" => action },
    );
    paper.form.set("NeedAppearances", true);
    saved(paper)
}

/// The kinds of the items on page 1, in the order of the file.
fn items(doc: &Document) -> Vec<String> {
    let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
    let Ok(entries) = page.get(b"Annots") else {
        return Vec::new();
    };
    let entries = doc.dereference(entries).unwrap().1.as_array().unwrap();
    let kind = |entry: &Object| {
        let item = doc.dereference(entry).unwrap().1.as_dict().unwrap();
        let kind = item.get(b"Subtype").unwrap().as_name().unwrap();
        String::from_utf8_lossy(kind).into_owned()
    };
    entries.iter().map(kind).collect()
}

fn form(doc: &Document) -> Option<&Dictionary> {
    doc.get_dict_in_dict(doc.catalog().unwrap(), b"AcroForm")
        .ok()
}

/// The fields of the form that a page also shows: a field that is only in one
/// of the two places cannot be filled.
fn fields_on_the_page(doc: &Document) -> Vec<String> {
    let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
    let list = |of: &Dictionary, key: &[u8]| -> Vec<ObjectId> {
        let list = of
            .get(key)
            .and_then(|list| doc.dereference(list))
            .unwrap()
            .1;
        let list = list.as_array().unwrap().iter();
        list.filter_map(|entry| entry.as_reference().ok()).collect()
    };
    let on_page = list(page, b"Annots");
    let fields = list(form(doc).unwrap(), b"Fields").into_iter();
    let name = |id: ObjectId| {
        let title = doc.get_dictionary(id).unwrap().get(b"T").unwrap();
        lopdf::decode_text_string(title).unwrap()
    };
    fields.filter(|id| on_page.contains(id)).map(name).collect()
}

fn difference(a: &RgbaImage, b: &RgbaImage) -> usize {
    assert_eq!(a.dimensions(), b.dimensions());
    let pairs = a.as_raw().iter().zip(b.as_raw());
    pairs.filter(|(a, b)| a.abs_diff(**b) > 8).count()
}

/// The number of pixels in `rect` that are not white.
fn ink(picture: &RgbaImage, [x0, y0, x1, y1]: [i64; 4]) -> usize {
    let rows = (picture.height() as i64 - y1 * 2)..(picture.height() as i64 - y0 * 2);
    let dots = rows.flat_map(|y| (x0 * 2..x1 * 2).map(move |x| (x as u32, y as u32)));
    dots.filter(|(x, y)| picture.get_pixel(*x, *y)[1] < 128)
        .count()
}

mutool_test! {
    async fn optimize_flatten_leaves_no_loose_item() {
        let desk = Desk::with(&mixed());
        let before = fs::read(desk.document()).unwrap();
        let expected = desk.picture_of_save_to_send().await;
        for (tool, file) in desk.both(true).await {
            let doc = load_guarded(&file).unwrap();
            assert_eq!(items(&doc), ["Link"], "{tool}");
            assert!(form(&doc).is_none(), "{tool}: the form is gone");
            let picture = desk.picture(&file).await;
            assert_eq!(difference(&expected, &picture), 0, "{tool}");
            for (what, place) in [("text", LINE), ("mark", SQUARE), ("rectangle", NO_LOOK)] {
                assert!(ink(&picture, place) > 50, "{tool}: the {what} is on the page");
            }
            assert_eq!(ink(&picture, HIDDEN), 0, "{tool}: a hidden item stays out");
        }
        assert_eq!(fs::read(desk.document()).unwrap(), before);
        assert_eq!(desk.work_files(), 0);
    }
}

mutool_test! {
    async fn with_the_option_for_fields_off_they_can_still_be_filled() {
        let desk = Desk::with(&mixed());
        for (tool, file) in desk.both(false).await {
            let doc = load_guarded(&file).unwrap();
            let kinds = items(&doc);
            assert_eq!(kinds, ["Widget", "Widget", "Widget", "Link"], "{tool}");
            assert_eq!(fields_on_the_page(&doc), ["line", "check", "signature"], "{tool}");
            let flag = form(&doc).unwrap().get(b"NeedAppearances");
            assert_eq!(flag.unwrap(), &Object::Boolean(true), "{tool}");
            let fields = crate::services::forms::read_form_fields(&file).unwrap();
            let line = fields.iter().find(|field| field.name == "line").unwrap();
            assert_eq!(line.value.as_deref(), Some("Ľúbi žltý kôň"), "{tool}");
            // The rectangle is a part of the page, and the text is not.
            let mut bare = doc;
            let page = bare.get_pages()[&1];
            bare.get_object_mut(page).unwrap().as_dict_mut().unwrap().remove(b"Annots");
            let without = desk.at("bare.pdf");
            bare.save(&without).unwrap();
            let picture = desk.picture(&without).await;
            assert!(ink(&picture, NO_LOOK) > 50, "{tool}: the rectangle");
            assert_eq!(ink(&picture, LINE), 0, "{tool}: the field");
            assert_eq!(ink(&picture, HIDDEN), 0, "{tool}: the hidden item");
        }
    }
}

mutool_test! {
    // mutool calls a drawing `/Annot<number>`, so an item whose number is a
    // name on the page gets another number. A field must keep its own: the
    // form names it.
    async fn a_field_keeps_its_number_when_a_page_uses_it_as_a_name() {
        let mut paper = Paper::new(1);
        let field = paper.text(0, "line", LINE, "text");
        let drawing = paper.drawing(10, 10, "0 g 0 0 10 10 re f", dictionary! {});
        let names = dictionary! { format!("Annot{}", field.0) => drawing };
        paper.page(0).set("Resources", dictionary! { "XObject" => names });
        let desk = Desk::with(&saved(paper));
        let file = desk.optimize(false).await.unwrap();
        assert_eq!(fields_on_the_page(&load_guarded(file).unwrap()), ["line"]);
    }
}

mutool_test! {
    async fn the_estimate_measures_what_the_run_writes() {
        let desk = Desk::with(&mixed());
        for with_fields in [true, false] {
            let run = desk.optimize(with_fields).await.unwrap();
            let args = json!({ "input": desk.document(), "options": {
                "linearize": false, "remove_unused": false, "subset_fonts": false,
                "object_streams": false, "strip_metadata": false, "remove_form_data": false,
                "make_searchable_ocr": null, "convert_pdfa": null, "ocr_dpi": null,
                "flatten_annotations": true, "flatten_include_forms": with_fields,
            }});
            let args = serde_json::from_value(args).unwrap();
            let estimate = estimate_optimize(&desk.state, args).await.unwrap();
            assert_eq!(estimate.method, EstimateMethod::DryRun);
            assert_eq!(estimate.estimated_bytes, fs::metadata(run).unwrap().len());
        }
    }
}

mutool_test! {
    async fn a_file_with_a_limit_is_unlocked_first() {
        let limited = fs::read(Path::new(FIXTURES).join("pdfs/password-permission.pdf")).unwrap();
        let desk = Desk::with(&limited);
        let error = desk.optimize(true).await.unwrap_err();
        assert!(matches!(error, AppError::Flatten(FlattenProblem::Protected)), "{error:?}");
        assert!(!desk.at("optimized.pdf").exists());
        assert_eq!(desk.pipeline(true, Vec::new()).await, Err("flat_protected".into()));
        let unlock = serde_json::from_value(json!({ "type": "unlock", "password": null })).unwrap();
        let file = desk.pipeline(true, vec![unlock]).await.unwrap();
        assert!(!load_guarded(file).unwrap().get_pages().is_empty());
    }
}

mutool_test! {
    async fn a_signed_file_stays_and_the_result_goes_to_another_name() {
        let signed = fs::read(Path::new(FIXTURES).join("signed/pyhanko-rsa.pdf")).unwrap();
        let desk = Desk::with(&signed);
        fs::write(desk.at("optimized.pdf"), &signed).unwrap();
        let error = desk.optimize(true).await.unwrap_err();
        assert_eq!(error.detail().as_deref(), Some("signed_file_kept"));
        assert_eq!(fs::read(desk.at("optimized.pdf")).unwrap(), signed);
        let file = desk.pipeline(true, Vec::new()).await.unwrap();
        assert!(form(&load_guarded(file).unwrap()).is_none());
        assert_eq!(fs::read(desk.document()).unwrap(), signed);
    }
}

mutool_test! {
    async fn a_letter_that_no_font_has_stops_the_tool_only_for_fields_in_the_page() {
        let mut paper = Paper::new(1);
        paper.text(0, "name", LINE, "\u{0628}");
        let desk = Desk::with(&saved(paper));
        let error = desk.optimize(true).await.unwrap_err();
        let lost = matches!(&error, AppError::Flatten(FlattenProblem::TextLost { field, .. }) if field == "name");
        assert!(lost, "{error:?}");
        assert!(!desk.at("optimized.pdf").exists());
        desk.optimize(false).await.unwrap();
        assert_eq!(desk.work_files(), 0);
    }
}

mutool_test! {
    // Oracle: the brief of the plan: after a cancel no work copy stays.
    async fn a_cancelled_flatten_writes_no_file() {
        let desk = Desk::with(&mixed());
        let token = CancellationToken::new();
        token.cancel();
        let output = desk.at("flat.pdf");
        let result = flatten_for_tool(&desk.state, &desk.document(), &output, true, token).await;
        assert!(matches!(result, Err(AppError::Cancelled)), "{result:?}");
        assert!(!output.exists());
        assert_eq!(desk.work_files(), 0);
    }
}
