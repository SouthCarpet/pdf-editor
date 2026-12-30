//! The proofs that `option_effect_tests.rs` names: each option of a tool or a
//! step changes the output file. The expected values come from the label of
//! the option and from the PDF specification, not from the code.
use crate::app_state::AppState;
use crate::commands::compare::{compare_visual, CompareArgs};
use crate::commands::compress::{compress_pdf, CompressArgs};
use crate::commands::crop::{crop_pdf, CropArgs, CropOptions};
use crate::commands::optimize::{optimize_pdf, OptimizeArgs, OptimizeOptions};
use crate::commands::pipeline_run::{run_on_files, PipelineRunArgs};
use crate::commands::unlock::{unlock_pdf, UnlockArgs};
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineEdge, PipelineNode, PipelineRunReport};
use crate::services::diff_engine::pixel_diff;
use crate::services::metadata::MetadataField;
use crate::services::pages::PageChoice;
use crate::services::pdf_editor;
use crate::services::pdf_guard::load_guarded;
use crate::sidecars::ghostscript::CompressionPreset;
use crate::util::progress::ProgressReporter;
use image::{Rgba, RgbaImage};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

/// A folder of the user and an app with a work folder of its own.
pub(super) struct Desk {
    pub files: TempDir,
    pub state: AppState,
    work: TempDir,
}

impl Desk {
    pub fn new() -> Self {
        let work = tempfile::tempdir().unwrap();
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        Self {
            files: tempfile::tempdir().unwrap(),
            state: AppState::new(pool).with_work_root(work.path().to_path_buf()),
            work,
        }
    }

    pub fn at(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    pub fn text(&self, name: &str) -> String {
        self.at(name).display().to_string()
    }

    /// Saves `doc` as a file of the user and gives its path.
    pub fn save(&self, name: &str, doc: &mut Document) -> String {
        doc.save(self.at(name)).unwrap();
        self.text(name)
    }

    pub fn work_files(&self) -> usize {
        std::fs::read_dir(self.work.path()).unwrap().count()
    }

    /// Runs `step` over the file `input` and gives the files of its results.
    pub async fn step(&self, step: NodeKind, input: &str) -> Vec<PathBuf> {
        let report = self.run_step(step, &[input.to_string()]).await;
        assert_eq!(report.errors, Vec::new());
        report.output_paths.iter().map(PathBuf::from).collect()
    }

    pub async fn run_step(&self, step: NodeKind, inputs: &[String]) -> PipelineRunReport {
        let save = NodeKind::Save {
            dir: self.text("out"),
            name_template: "{stem}".into(),
        };
        let node = |id: &str, kind| PipelineNode {
            id: id.into(),
            kind,
        };
        let args = PipelineRunArgs {
            pipeline: Pipeline {
                nodes: vec![node("step", step), node("save", save)],
                edges: vec![PipelineEdge {
                    from: "step".into(),
                    to: "save".into(),
                }],
            },
            inputs: inputs.to_vec(),
            job_id: "step".into(),
        };
        let (sender, _receiver) = tokio::sync::mpsc::channel(64);
        let reporter = ProgressReporter::new("step".into(), sender);
        run_on_files(&self.state, &args, &reporter, CancellationToken::new()).await
    }
}

/// A document with one page for each `(width, height, content)`.
pub(super) fn pages(of: &[(i64, i64, &str)]) -> Document {
    let mut doc = Document::with_version("1.7");
    let tree = doc.new_object_id();
    let mut kids: Vec<Object> = Vec::new();
    for (width, height, content) in of {
        let content = doc.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
        let page = dictionary! {
            "Type" => "Page", "Parent" => tree, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), (*width).into(), (*height).into()],
            "Resources" => dictionary! {},
        };
        kids.push(doc.add_object(page).into());
    }
    let tree_of = dictionary! { "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids };
    doc.set_object(tree, tree_of);
    let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    doc.trailer.set("Root", root);
    doc
}

/// Pages 1 to 5, 101 to 105 points wide, so the width names the page.
fn five() -> Document {
    pages(&[101, 102, 103, 104, 105].map(|width| (width, 200, "")))
}

pub(super) fn page_ids(doc: &Document) -> Vec<ObjectId> {
    doc.get_pages().into_values().collect()
}

pub(super) fn page_dict(doc: &Document, page: usize) -> &Dictionary {
    doc.get_dictionary(page_ids(doc)[page - 1]).unwrap()
}

/// The four numbers of a box of page `page` (from 1).
pub(super) fn page_box(doc: &Document, page: usize, name: &str) -> Option<[f32; 4]> {
    let numbers = page_dict(doc, page).get(name.as_bytes()).ok()?;
    let numbers = numbers.as_array().unwrap().iter();
    let numbers: Vec<f32> = numbers.map(|number| number.as_float().unwrap()).collect();
    Some(numbers.try_into().unwrap())
}

/// The width of each page of the file.
pub(super) fn widths(path: &Path) -> Vec<f32> {
    let doc = load_guarded(path).unwrap();
    let pages = 1..=doc.get_pages().len();
    pages
        .map(|page| page_box(&doc, page, "MediaBox").unwrap()[2])
        .collect()
}

macro_rules! real_test {
    ($(#[$note:meta])* async fn $name:ident() $body:block) => {
        $(#[$note])*
        #[tokio::test]
        #[cfg_attr(
            not(feature = "sidecar-tests"),
            ignore = "needs the real sidecars; --features sidecar-tests"
        )]
        async fn $name() $body
    };
}
pub(super) use real_test;

// ---- Pages ----

/// Input: five pages with widths 101 to 105. Expected: only the listed pages,
/// in the order that the tool promises.
#[tokio::test]
async fn the_page_tools_follow_their_page_lists() {
    let desk = Desk::new();
    let input = PathBuf::from(desk.save("in.pdf", &mut five()));
    let out = desk.at("out.pdf");

    pdf_editor::extract_pages(&input, &[2, 4], &out).unwrap();
    assert_eq!(widths(&out), [102.0, 104.0], "extract");
    pdf_editor::delete_pages(&input, &[2, 4], &out).unwrap();
    assert_eq!(widths(&out), [101.0, 103.0, 105.0], "delete");
    pdf_editor::reorder_pages(&input, &[5, 1, 3, 2, 4], &out).unwrap();
    assert_eq!(widths(&out), [105.0, 101.0, 103.0, 102.0, 104.0], "reorder");
    let parts =
        pdf_editor::split_pdf(&input, &[1..=2, 5..=5], desk.files.path(), |_| Ok(())).unwrap();
    let parts: Vec<_> = parts.iter().map(|part| widths(part)).collect();
    assert_eq!(parts, [vec![101.0, 102.0], vec![105.0]], "split");
    pdf_editor::rotate_pages(&input, &[(3, 90)], &out).unwrap();
    assert_eq!(turned_pages(&out), [3], "rotate");
}

/// The pages (from 1) with a turn of 90 degrees.
fn turned_pages(path: &Path) -> Vec<usize> {
    let doc = load_guarded(path).unwrap();
    let turn = |page: usize| {
        page_dict(&doc, page)
            .get(b"Rotate")
            .and_then(Object::as_i64)
    };
    let is_turned = |page: &usize| turn(*page).is_ok_and(|turn| turn == 90);
    (1..=doc.get_pages().len()).filter(is_turned).collect()
}

/// The same for the steps of the Pipeline.
#[tokio::test]
async fn the_page_steps_follow_their_page_lists() {
    let desk = Desk::new();
    let input = desk.save("in.pdf", &mut five());

    let extracted = desk
        .step(NodeKind::Extract { pages: vec![2, 4] }, &input)
        .await;
    assert_eq!(widths(&extracted[0]), [102.0, 104.0], "extract");
    let deleted = desk
        .step(NodeKind::OrganizeDelete { pages: vec![2, 4] }, &input)
        .await;
    assert_eq!(widths(&deleted[0]), [101.0, 103.0, 105.0], "delete");
    let new_order = vec![5, 1, 3, 2, 4];
    let ordered = desk
        .step(NodeKind::OrganizeReorder { new_order }, &input)
        .await;
    assert_eq!(
        widths(&ordered[0]),
        [105.0, 101.0, 103.0, 102.0, 104.0],
        "reorder"
    );
    let ranges = vec![[1, 2], [5, 5]];
    let parts = desk.step(NodeKind::Split { ranges }, &input).await;
    let parts: Vec<_> = parts.iter().map(|part| widths(part)).collect();
    assert_eq!(parts, [vec![101.0, 102.0], vec![105.0]], "split");
    let rotations = vec![[3, 90]];
    let turned = desk
        .step(NodeKind::OrganizeRotate { rotations }, &input)
        .await;
    assert_eq!(turned_pages(&turned[0]), [3], "rotate");
    let blank = NodeKind::OrganizeInsertBlank {
        after_page_index: 1,
        width: 77.0,
        height: 88.0,
    };
    let blank = desk.step(blank, &input).await;
    let doc = load_guarded(&blank[0]).unwrap();
    assert_eq!(
        page_box(&doc, 3, "MediaBox"),
        Some([0.0, 0.0, 77.0, 88.0]),
        "insert"
    );
}

#[tokio::test]
async fn a_blank_page_has_the_size_that_the_user_gave() {
    let desk = Desk::new();
    let input = PathBuf::from(desk.save("in.pdf", &mut five()));
    let out = desk.at("out.pdf");

    pdf_editor::insert_blank_page(&input, -1, &out, 77.0, 88.0).unwrap();

    let first = page_box(&load_guarded(&out).unwrap(), 1, "MediaBox");
    assert_eq!(first, Some([0.0, 0.0, 77.0, 88.0]));
}

// ---- Crop ----

async fn crop(desk: &Desk, input: &str, options: CropOptions) -> [f32; 4] {
    let args = CropArgs {
        input: input.into(),
        output: desk.text("cropped.pdf"),
        options,
        job_id: "crop".into(),
    };
    crop_pdf(&desk.state, args).await.unwrap().bbox_applied
}

/// Input: three pages, and a box of x 10, y 20, width 30 and height 40.
/// Expected: `/CropBox` with two corners on the chosen pages only.
#[tokio::test]
async fn a_crop_follows_its_box_and_its_pages() {
    let desk = Desk::new();
    let input = desk.save("in.pdf", &mut pages(&[(100, 100, ""); 3]));
    let boxes = || {
        let doc = load_guarded(desk.at("cropped.pdf")).unwrap();
        [1, 2, 3].map(|page| page_box(&doc, page, "CropBox"))
    };
    let expected = Some([10.0, 20.0, 40.0, 60.0]);

    let each = CropOptions::to([10.0, 20.0, 30.0, 40.0]);
    crop(&desk, &input, each.clone()).await;
    assert_eq!(boxes(), [expected; 3]);
    for (chosen, cropped) in [
        (PageChoice::Odd, [expected, None, expected]),
        (PageChoice::Even, [None, expected, None]),
        (PageChoice::List(vec![2, 3]), [None, expected, expected]),
    ] {
        let options = CropOptions {
            pages: chosen.clone(),
            ..each.clone()
        };
        crop(&desk, &input, options).await;
        assert_eq!(boxes(), cropped, "{chosen:?}");
    }
}

/// Input: three pages, and one time a page 9 to crop, one time a page 9 whose
/// content gives the box. Expected: a message, and no file.
#[tokio::test]
async fn a_crop_stops_for_a_page_that_does_not_exist() {
    let desk = Desk::new();
    let input = desk.save("in.pdf", &mut pages(&[(100, 100, ""); 3]));
    let chosen = CropOptions {
        pages: PageChoice::List(vec![1, 9]),
        ..CropOptions::to([10.0, 20.0, 30.0, 40.0])
    };
    let sample = CropOptions {
        page_index: 8,
        ..CropOptions::automatic()
    };
    for options in [chosen, sample] {
        let args = CropArgs {
            input: input.clone(),
            output: desk.text("cropped.pdf"),
            options,
            job_id: "crop".into(),
        };
        let error = crop_pdf(&desk.state, args).await.unwrap_err();
        assert_eq!(error.key(), "page_missing");
        assert!(!desk.at("cropped.pdf").exists());
    }
}

real_test! {
    /// Input: a black box near the top of a page whose corner is not 0, with
    /// each turn. Expected: the crop box is that black box, in the numbers of
    /// the page.
    async fn an_automatic_crop_finds_the_content_at_its_height() {
        let desk = Desk::new();
        for turn in [0, 90, 180, 270] {
            let mut doc = pages(&[(100, 200, "0 g 40 180 20 30 re f")]);
            let page = page_ids(&doc)[0];
            let page = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
            page.set("MediaBox", vec![10.into(), 20.into(), 110.into(), 220.into()]);
            page.set("Rotate", turn);
            let input = desk.save("in.pdf", &mut doc);

            let found = crop(&desk, &input, CropOptions::automatic()).await;

            let near = found.iter().zip([40.0, 180.0, 20.0, 30.0]).all(|(a, b)| (a - b).abs() < 1.5);
            assert!(near, "turn {turn}: {found:?}");
        }
    }
}

real_test! {
    /// Input: page 1 with a black square at x 20 and a light one that ends at
    /// x 90, page 2 with a black square at x 50. Expected: the light one counts
    /// only below its brightness (230), and the sample page gives the box.
    async fn an_automatic_crop_follows_its_sample_page_and_its_threshold() {
        let desk = Desk::new();
        let first = "0 g 20 40 10 10 re f 0.9 g 80 40 10 10 re f";
        let input = desk.save("in.pdf", &mut pages(&[(100, 100, first), (100, 100, "50 40 10 10 re f")]));
        let found = |page_index, auto_detect_threshold| {
            let options = CropOptions { page_index, auto_detect_threshold, ..CropOptions::automatic() };
            crop(&desk, &input, options)
        };
        let near = |found: [f32; 4], x: f32, width: f32| {
            assert!((found[0] - x).abs() < 1.5 && (found[2] - width).abs() < 1.5, "{found:?}");
        };

        near(found(0, 240).await, 20.0, 70.0);
        near(found(0, 100).await, 20.0, 10.0);
        near(found(1, 240).await, 50.0, 10.0);
    }
}

// ---- Compare ----

real_test! {
    /// Input: a page of 100 x 50 points. Expected: 144 dpi is two pixels for
    /// each point.
    async fn compare_draws_the_pages_at_its_resolution() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut pages(&[(100, 50, "")]));
        for (dpi, size) in [(72, (100, 50)), (144, (200, 100))] {
            let args = CompareArgs {
                left: input.clone(), right: input.clone(), job_id: "c".into(), dpi, tolerance: 0.0,
            };
            let compared = compare_visual(&desk.state, args).await.unwrap();
            let picture = image::open(&compared.pages[0].diff_image).unwrap();
            assert_eq!((picture.width(), picture.height()), size, "{dpi} dpi");
        }
    }
}

/// Input: two greys that differ by 51 of 255, which is 20 percent.
#[test]
fn a_pixel_inside_the_tolerance_is_no_change() {
    let picture = |grey| RgbaImage::from_pixel(4, 4, Rgba([grey, grey, grey, 255]));
    let changed = |tolerance| pixel_diff(&picture(100), &picture(151), tolerance).1;

    assert_eq!(changed(0.25), 0.0);
    assert_eq!(changed(0.15), 1.0);
}

// ---- Compress ----

/// One page of 288 x 288 points with an RGB picture of `side` pixels.
pub(super) fn with_picture(side: u32) -> Document {
    let mut doc = pages(&[(288, 288, "q 288 0 0 288 0 0 cm /Im Do Q")]);
    let noise = |x: u32, y: u32| {
        [
            (x * 7 % 256) as u8,
            (y * 5 % 256) as u8,
            ((x + y) % 256) as u8,
        ]
    };
    let pixels = (0..side).flat_map(|y| (0..side).flat_map(move |x| noise(x, y)));
    let picture = Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => side as i64,
            "Height" => side as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        },
        pixels.collect(),
    );
    let picture = doc.add_object(picture);
    let page = page_ids(&doc)[0];
    let page = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
    let resources = dictionary! { "XObject" => dictionary! { "Im" => picture } };
    page.set("Resources", resources);
    doc
}

/// Each picture of the file.
pub(super) fn pictures(doc: &Document) -> Vec<&Stream> {
    let streams = doc
        .objects
        .values()
        .filter_map(|object| object.as_stream().ok());
    let kind = |stream: &Stream| {
        stream
            .dict
            .get(b"Subtype")
            .and_then(Object::as_name)
            .ok()
            .map(<[u8]>::to_vec)
    };
    let is_picture = |stream: &&Stream| kind(stream) == Some(b"Image".to_vec());
    streams.filter(is_picture).collect()
}

real_test! {
    /// Input: a picture with 300 dpi, 1200 pixels on 288 points. Expected: 150,
    /// 96 and 72 dpi, which the presets promise.
    async fn each_preset_makes_the_pictures_smaller_than_the_one_before() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut with_picture(1200));
        let mut sides = Vec::new();
        for preset in [CompressionPreset::Recommended, CompressionPreset::High, CompressionPreset::Maximum] {
            let args = CompressArgs {
                input: input.clone(), output: desk.text("out.pdf"),
                options: preset.into(), job_id: "c".into(),
            };
            compress_pdf(&desk.state, args).await.unwrap();
            let doc = load_guarded(desk.at("out.pdf")).unwrap();
            sides.push(pictures(&doc)[0].dict.get(b"Width").unwrap().as_i64().unwrap());
        }
        assert_eq!(sides, [600, 384, 288]);
    }
}

// ---- Optimize ----

/// A file with something for each part of Optimize: metadata, a form field and
/// a font that the page names and does not use.
fn untidy() -> Document {
    let mut doc = pages(&[(200, 200, "10 10 50 50 re f")]);
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    let field = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx",
        "T" => Object::string_literal("name"),
        "Rect" => vec![10.into(), 100.into(), 90.into(), 120.into()],
    });
    let page = page_ids(&doc)[0];
    let page = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
    page.set("Annots", vec![Object::from(field)]);
    page.set(
        "Resources",
        dictionary! { "Font" => dictionary! { "NotUsed" => font } },
    );
    let info = doc.add_object(dictionary! { "Title" => Object::string_literal("Secret plan") });
    doc.trailer.set("Info", info);
    let form = dictionary! { "Fields" => vec![Object::from(field)] };
    doc.catalog_mut().unwrap().set("AcroForm", form);
    doc
}

fn holds(path: &Path, part: &[u8]) -> bool {
    let bytes = std::fs::read(path).unwrap();
    bytes.windows(part.len()).any(|window| window == part)
}

fn names_its_font(path: &Path) -> bool {
    let doc = load_guarded(path).unwrap();
    let resources = page_dict(&doc, 1).get(b"Resources").unwrap();
    let (_, resources) = doc.dereference(resources).unwrap();
    let fonts = resources.as_dict().unwrap().get(b"Font");
    fonts.is_ok_and(|fonts| {
        let (_, fonts) = doc.dereference(fonts).unwrap();
        fonts.as_dict().unwrap().has(b"NotUsed")
    })
}

pub(super) async fn optimize(desk: &Desk, input: &str, options: OptimizeOptions) -> PathBuf {
    let output = desk.at("optimized.pdf");
    let args = OptimizeArgs {
        input: input.into(),
        output: output.display().to_string(),
        options,
        job_id: "optimize".into(),
    };
    optimize_pdf(&desk.state, args).await.unwrap();
    output
}

real_test! {
    /// Input: each option alone, and all of them. Expected: the mark that the
    /// option leaves in the file, and no other mark. All together show that no
    /// part undoes another one.
    async fn each_part_of_optimize_changes_the_file() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut untidy());
        let marks = |path: &Path| {
            let doc = load_guarded(path).unwrap();
            [
                holds(path, b"/Linearized"),
                holds(path, b"/ObjStm"),
                !names_its_font(path),
                !doc.trailer.has(b"Info"),
                !doc.catalog().unwrap().has(b"AcroForm"),
            ]
        };
        let options = |on: [bool; 5]| OptimizeOptions {
            linearize: on[0], object_streams: on[1], remove_unused: on[2],
            remove_metadata: MetadataField::ALL.into_iter().filter(|_| on[3]).collect(),
            remove_form_data: on[4], ..OptimizeOptions::default()
        };

        for part in 0..5 {
            let mut on = [false; 5];
            on[part] = true;
            let made = optimize(&desk, &input, options(on)).await;
            assert_eq!(marks(&made), on, "part {part}");
        }
        let made = optimize(&desk, &input, options([true; 5])).await;
        assert_eq!(marks(&made), [true; 5], "all parts");
        assert_eq!(marks(Path::new(&input)), [false; 5], "the input");
    }
}

/// A page with the letters "Hi" in a font of Windows that is whole in the file.
fn with_whole_font() -> Document {
    let font_file = std::fs::read("C:/Windows/Fonts/arial.ttf").unwrap();
    let mut doc = pages(&[(200, 200, "BT /F 20 Tf 10 10 Td (Hi) Tj ET")]);
    let length = font_file.len() as i64;
    let file = doc.add_object(Stream::new(dictionary! { "Length1" => length }, font_file));
    let descriptor = doc.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => "ArialMT", "Flags" => 32, "ItalicAngle" => 0,
        "FontBBox" => vec![(-665).into(), (-325).into(), 2000.into(), 1006.into()],
        "Ascent" => 905, "Descent" => -212, "CapHeight" => 716, "StemV" => 80, "FontFile2" => file,
    });
    let widths: Vec<Object> = (32..=126).map(|_| 600.into()).collect();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "ArialMT", "FirstChar" => 32,
        "LastChar" => 126, "Widths" => widths, "Encoding" => "WinAnsiEncoding",
        "FontDescriptor" => descriptor,
    });
    let page = page_ids(&doc)[0];
    let page = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
    page.set(
        "Resources",
        dictionary! { "Font" => dictionary! { "F" => font } },
    );
    doc
}

real_test! {
    /// Input: two letters of a font that is whole in the file. Expected: less
    /// than a tenth of the font stays.
    async fn optimize_subsets_the_fonts() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut with_whole_font());
        let font_bytes = |path: &Path| {
            let doc = load_guarded(path).unwrap();
            let descriptor = doc.objects.values().filter_map(|object| object.as_dict().ok());
            let file = descriptor.filter_map(|dict| dict.get(b"FontFile2").ok()).next().unwrap();
            let (_, file) = doc.dereference(file).unwrap();
            let file = file.as_stream().unwrap();
            file.decompressed_content().unwrap_or_else(|_| file.content.clone()).len()
        };

        let options = OptimizeOptions { subset_fonts: true, ..OptimizeOptions::default() };
        let made = optimize(&desk, &input, options).await;

        let (whole, subset) = (font_bytes(Path::new(&input)), font_bytes(&made));
        assert!(subset * 10 < whole, "{subset} of {whole} bytes stay");
    }
}

/// The part of the PDF/A standard that the XMP of the file names.
pub(super) fn pdf_a_part(path: &Path) -> Option<u8> {
    let bytes = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let after = text.split("pdfaid:part").nth(1)?;
    after
        .chars()
        .find(char::is_ascii_digit)?
        .to_digit(10)
        .map(|part| part as u8)
}

real_test! {
    async fn optimize_writes_the_version_of_pdf_a_that_the_user_chose() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut with_whole_font());
        for version in [1, 2, 3] {
            let options = OptimizeOptions { convert_pdfa: Some(version), ..OptimizeOptions::default() };
            let made = optimize(&desk, &input, options).await;
            assert_eq!(pdf_a_part(&made), Some(version));
        }
    }
}

// ---- Unlock ----

real_test! {
    /// Oracle: `scripts/generate-fixtures.ps1` locks the file with "user".
    async fn an_unlock_with_the_password_opens_the_file_and_a_wrong_one_does_not() {
        let desk = Desk::new();
        let locked = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pdfs/password-open.pdf");
        let unlock = |password: &str| {
            let args = UnlockArgs {
                input: locked.into(), output: desk.text("open.pdf"),
                password: Some(password.into()), job_id: "u".into(),
            };
            unlock_pdf(&desk.state, args)
        };

        let wrong = unlock("nobody").await.unwrap_err();
        assert_eq!(wrong.key(), "password_invalid");
        assert!(!desk.at("open.pdf").exists());
        unlock("user").await.unwrap();
        assert!(load_guarded(desk.at("open.pdf")).is_ok());

        let step = NodeKind::Unlock { password: Some("user".into()) };
        let opened = desk.step(step, locked).await;
        assert!(load_guarded(&opened[0]).is_ok());
        assert_eq!(desk.work_files(), 0);
    }
}

real_test! {
    /// Input: a file whose last object is its Info. "Remove metadata" of all
    /// fields takes that object out. Expected: qpdf has nothing to say.
    async fn a_file_without_its_metadata_has_no_warning_of_qpdf() {
        let desk = Desk::new();
        let mut doc = pages(&[(300, 200, "")]);
        let info = doc.add_object(dictionary! { "Title" => Object::string_literal("name") });
        doc.trailer.set("Info", info);
        let input = desk.save("in.pdf", &mut doc);
        let options = OptimizeOptions {
            remove_metadata: MetadataField::ALL.to_vec(),
            ..OptimizeOptions::default()
        };

        let made = optimize(&desk, &input, options).await;

        let qpdf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("sidecars/qpdf-x86_64-pc-windows-msvc.exe");
        let check = std::process::Command::new(qpdf).arg("--check").arg(made).output().unwrap();
        let said = String::from_utf8_lossy(&[check.stdout, check.stderr].concat()).into_owned();
        assert!(check.status.success() && !said.contains("WARNING"), "{said}");
    }
}
