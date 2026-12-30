//! Each picture of a page shows the text of its form fields (plan 177 A6,
//! controller call 3), with the real mutool. Oracles: the copy of "Save to
//! send", which has its own tests against the viewer (`flatten_tests`), and
//! the rules of the call: the file of the user stays, one work copy for one
//! run, and no copy is left.
use super::compare::{compare_visual, CompareArgs};
use super::convert_export::{convert_pdf_export, ExportArgs, ExportFormat, ExportOptions};
use super::crop::{crop_pdf, CropArgs, CropOptions};
use super::flatten::{make_flat_copy, FlatCopyArgs};
use super::render::{render_pages, PagePicturesArgs};
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::drawn_file::DrawnFile;
use crate::services::flatten::paper_tests::Paper;
use crate::sidecars::manager::SidecarRunSpec;
use crate::util::file_stamp::FileStamp;
use image::RgbaImage;
use lopdf::{dictionary, Dictionary, Object};
use sha2::{Digest, Sha256};
use sqlx::sqlite::SqlitePoolOptions;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tempfile::TempDir;

const JOB: &str = "print";
const DPI: u32 = 144;
const BOX: [i64; 4] = [40, 60, 240, 90];
const SLOVAK: &str = "Ľúbi žltý kôň, čučoriedky";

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
    cache: TempDir,
    state: AppState,
}

impl Desk {
    fn with(paper: Paper) -> Self {
        let work = tempfile::tempdir().unwrap();
        let pool = SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        let desk = Self {
            files: tempfile::tempdir().unwrap(),
            cache: tempfile::tempdir().unwrap(),
            state: AppState::new(pool).with_work_root(work.path().to_path_buf()),
            work,
        };
        paper.save(&desk.document());
        desk
    }

    fn document(&self) -> PathBuf {
        self.files.path().join("document.pdf")
    }

    fn args(&self, file: &Path, pages: u32) -> PagePicturesArgs {
        PagePicturesArgs {
            path: file.display().to_string(),
            pages,
            dpi: DPI,
            job_id: JOB.into(),
        }
    }

    /// Prints the first `pages` pages of the document.
    async fn print(&self, pages: u32) -> AppResult<Vec<String>> {
        self.print_then(&self.document(), pages, |_| {}).await
    }

    async fn print_then(
        &self,
        file: &Path,
        pages: u32,
        on_page: impl Fn(u32) + Send + Sync,
    ) -> AppResult<Vec<String>> {
        let args = self.args(file, pages);
        render_pages(&self.state, self.cache.path(), &args, on_page).await
    }

    async fn printed(&self, pages: u32) -> Vec<RgbaImage> {
        let pictures = self.print(pages).await.unwrap();
        pictures.iter().map(open).collect()
    }

    /// Page `page` (from 0) of `file` as mutool alone draws it.
    async fn by_mutool(&self, file: &Path, page: u32) -> RgbaImage {
        let png = self.files.path().join("page.png");
        let file = DrawnFile::as_it_is(file);
        let mupdf = &self.state.mupdf;
        mupdf
            .render_page_to_png(&file, page, &png, DPI, None)
            .await
            .unwrap();
        open(&png)
    }

    /// The copy of "Save to send".
    async fn flat_copy(&self) -> PathBuf {
        let document = self.document().display().to_string();
        let args = FlatCopyArgs {
            input: document.clone(),
            source: document,
            without_notes: false,
            signature_may_go: false,
            job_id: "flat".into(),
        };
        let copy = make_flat_copy(&self.state, args, |_| {}).await.unwrap();
        let flat = self.files.path().join("flat.pdf");
        fs::rename(copy.path, &flat).unwrap();
        flat
    }

    fn work_files(&self) -> Vec<String> {
        names(self.work.path())
    }

    /// The names of the PDF files in the folder of a run.
    fn copies(&self) -> Vec<String> {
        let files = walkdir::WalkDir::new(self.work.path()).into_iter();
        let names = files.map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned());
        names.filter(|name| name.ends_with(".pdf")).collect()
    }
}

fn open(picture: impl AsRef<Path>) -> RgbaImage {
    image::open(picture).unwrap().into_rgba8()
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    names.collect()
}

/// The share of the pixels that differ by more than 8 of 255.
fn difference(a: &RgbaImage, b: &RgbaImage) -> f64 {
    assert_eq!(a.dimensions(), b.dimensions());
    let differs = |(a, b): &(&u8, &u8)| a.abs_diff(**b) > 8;
    let many = a.as_raw().iter().zip(b.as_raw()).filter(differs).count();
    many as f64 / a.as_raw().len() as f64
}

/// The number of dark pixels of a page.
fn all_ink(picture: &RgbaImage) -> usize {
    picture.pixels().filter(|pixel| pixel[0] < 128).count()
}

/// The number of dark pixels in `rect` of a page that is not turned.
fn ink(picture: &RgbaImage, [x0, y0, x1, y1]: [i64; 4]) -> usize {
    let rows = (picture.height() as i64 - y1 * 2)..(picture.height() as i64 - y0 * 2);
    let dots = rows.flat_map(|y| (x0 * 2..x1 * 2).map(move |x| (x as u32, y as u32)));
    dots.filter(|(x, y)| picture.get_pixel(*x, *y)[0] < 128)
        .count()
}

type Draw = fn(&mut Paper, usize);

/// One page for each kind of field that a file can have with no look, or with
/// one that is not right any more.
const FIELDS: [(&str, Draw); 9] = [
    ("a Slovak value", |paper, page| {
        paper.text(page, "line", BOX, SLOVAK);
    }),
    ("an automatic text size", |paper, page| {
        let field = paper.text(page, "auto", BOX, SLOVAK);
        paper.set(field, "DA", Object::string_literal("/Helv 0 Tf 0 g"));
    }),
    ("several lines", |paper, page| {
        let field = paper.text(page, "lines", [40, 60, 240, 150], "Žltá\nčiara\nľan");
        paper.set(field, "Ff", 1 << 12);
    }),
    ("a password", |paper, page| {
        let field = paper.text(page, "secret", BOX, "heslo");
        paper.set(field, "Ff", 1 << 13);
    }),
    ("a comb", |paper, page| {
        let field = paper.text(page, "comb", BOX, "ŽĽČ12");
        paper.set(field, "Ff", 1 << 24);
        paper.set(field, "MaxLen", 8);
    }),
    ("a choice", |paper, page| {
        let field = paper.text(page, "choice", BOX, "Košice");
        paper.set(field, "FT", "Ch");
        paper.set(field, "Ff", 1 << 17);
        let options = ["Žilina", "Košice"].map(lopdf::text_string).to_vec();
        paper.set(field, "Opt", options);
    }),
    ("a turned page", |paper, page| {
        paper.text(page, "turned", BOX, SLOVAK);
        paper.page(page).set("Rotate", 90);
    }),
    ("a check box", |paper, page| {
        check_box(paper, page, BOX);
    }),
    ("a field on a layer that is shown", |paper, page| {
        let layer = paper.layers(&[false])[0];
        let field = paper.text(page, "layer", BOX, SLOVAK);
        paper.set(field, "OC", layer);
    }),
];

/// A checked box as a form has it whose program draws nothing.
fn check_box(paper: &mut Paper, page: usize, rect: [i64; 4]) {
    let keys = dictionary! { "FT" => "Btn", "V" => "Yes", "AS" => "Yes" };
    paper.field(page, "check", rect, keys);
}

fn every_field() -> Paper {
    let mut paper = Paper::new(FIELDS.len());
    for (page, (_, draw)) in FIELDS.iter().enumerate() {
        draw(&mut paper, page);
    }
    paper
}

/// One page with a look that shows another value than `/V`, and the flag that
/// says so.
fn old_look() -> Paper {
    let mut paper = Paper::new(1);
    let look = paper.look(200, 30, "0 g 0 0 200 30 re f");
    let field = paper.text(0, "old", BOX, SLOVAK);
    paper.set(field, "AP", look);
    paper.form.set("NeedAppearances", true);
    paper
}

mutool_test! {
    async fn print_draws_the_letters_of_a_field() {
        let desk = Desk::with(every_field());
        let flat = desk.flat_copy().await;
        let printed = desk.printed(FIELDS.len() as u32).await;
        let empty = all_ink(&Desk::with(Paper::new(1)).printed(1).await[0]);
        let mut wrong = Vec::new();
        for ((page, picture), (name, _)) in (0..).zip(&printed).zip(FIELDS) {
            let expected = desk.by_mutool(&flat, page).await;
            let share = difference(&expected, picture);
            let dark = all_ink(&expected) - empty;
            if share > 0.0 || dark < 100 {
                wrong.push(format!("{name}: {share:.4} differs, {dark} dark pixels"));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }
}

/// A button with no `/AP`: its keys, and if a mark shows (ISO 32000-1,
/// 12.7.4.2; the viewer shows a check mark or a dot, and nothing else).
fn buttons() -> [(&'static str, Dictionary, bool); 8] {
    const RADIO: i64 = 1 << 15;
    const PUSH: i64 = 1 << 16;
    [
        ("a checked box", dictionary! { "AS" => "Agree" }, true),
        (
            "a box that is not checked",
            dictionary! { "AS" => "Off" },
            false,
        ),
        ("a value and no state", dictionary! { "V" => "Yes" }, true),
        ("no value and no state", dictionary! {}, false),
        (
            "a radio button",
            dictionary! { "Ff" => RADIO, "AS" => "B" },
            true,
        ),
        (
            "a radio button that is off",
            dictionary! { "Ff" => RADIO, "V" => "B", "AS" => "Off" },
            false,
        ),
        (
            "a push button",
            dictionary! { "Ff" => PUSH, "V" => "Yes" },
            false,
        ),
        (
            "a state that wins over the value",
            dictionary! { "V" => "Yes", "AS" => "Off" },
            false,
        ),
    ]
}

mutool_test! {
    async fn a_button_with_no_look_prints_its_mark_as_save_to_send_draws_it() {
        const SQUARE: [i64; 4] = [40, 60, 60, 80];
        let buttons = buttons();
        let mut paper = Paper::new(buttons.len() + 1);
        for (page, (_, keys, _)) in buttons.iter().enumerate() {
            let mut keys = keys.clone();
            keys.set("FT", "Btn");
            paper.field(page, &format!("button {page}"), SQUARE, keys);
        }
        // A group names its button in `/V`; with no look and no state in the
        // file nobody knows which one that is, so no button shows a mark.
        let group = paper.doc.add_object(dictionary! {
            "FT" => "Btn", "Ff" => 1 << 15, "T" => lopdf::text_string("group"), "V" => "B",
        });
        paper.item(buttons.len(), "Widget", SQUARE, dictionary! { "Parent" => group });
        let desk = Desk::with(paper);
        let flat = desk.flat_copy().await;

        let printed = desk.printed(buttons.len() as u32 + 1).await;

        let expected = buttons.iter().map(|(name, _, has_mark)| (*name, *has_mark));
        let expected: Vec<_> = expected.chain([("a group", false)]).collect();
        let shown = |picture| ink(picture, SQUARE) > 50;
        let found: Vec<_> = expected.iter().map(|(name, _)| *name)
            .zip(printed.iter().map(shown)).collect();
        assert_eq!(found, expected);
        for (page, picture) in (0..).zip(&printed) {
            let copy = desk.by_mutool(&flat, page).await;
            assert_eq!(difference(&copy, picture), 0.0, "page {page}");
        }
    }
}

mutool_test! {
    async fn print_draws_the_value_and_not_the_old_look() {
        let desk = Desk::with(old_look());
        let expected = desk.by_mutool(&desk.flat_copy().await, 0).await;
        let printed = desk.printed(1).await;
        assert!(ink(&printed[0], BOX) < 4000, "the black look is gone");
        assert_eq!(difference(&expected, &printed[0]), 0.0);
    }
}

mutool_test! {
    async fn compare_export_and_crop_draw_the_letters_too() {
        let desk = Desk::with(every_field());
        let flat = desk.flat_copy().await;
        let [document, copy] = [desk.document(), flat.clone()].map(|p| p.display().to_string());

        let args = CompareArgs {
            left: document.clone(), right: copy.clone(), job_id: "c".into(), dpi: 72, tolerance: 0.1,
        };
        let compared = compare_visual(&desk.state, args).await.unwrap();
        let changed = compared.pages.iter().map(|page| page.changed_pixel_ratio);
        assert_eq!(changed.collect::<Vec<_>>(), vec![0.0; FIELDS.len()], "Compare");
        assert_eq!(desk.copies(), Vec::<String>::new(), "Compare keeps no copy");

        let export = |input: &str, folder: &str| -> ExportArgs {
            let out_dir = desk.files.path().join(folder).display().to_string();
            let options = ExportOptions::of(ExportFormat::Png);
            ExportArgs { input: input.into(), options, out_dir, job_id: "e".into() }
        };
        let made = convert_pdf_export(&desk.state, export(&document, "a")).await.unwrap();
        let expected = convert_pdf_export(&desk.state, export(&copy, "b")).await.unwrap();
        assert_eq!(made.output_paths.len(), FIELDS.len());
        for (made, expected) in made.output_paths.iter().zip(&expected.output_paths) {
            assert_eq!(difference(&open(expected), &open(made)), 0.0, "Export: {made}");
        }

        let crop = |input: &str| -> CropArgs {
            let output = desk.files.path().join("crop.pdf").display().to_string();
            let options = CropOptions::automatic();
            CropArgs { input: input.into(), output, options, job_id: "crop".into() }
        };
        let found = crop_pdf(&desk.state, crop(&document)).await.unwrap();
        let expected = crop_pdf(&desk.state, crop(&copy)).await.unwrap();
        assert_eq!(found.bbox_applied, expected.bbox_applied, "Crop");
        assert_eq!(desk.copies(), Vec::<String>::new());
    }
}

mutool_test! {
    async fn a_print_leaves_the_file_as_it_is_and_no_copy() {
        let desk = Desk::with(every_field());
        let document = desk.document();
        let mut rights = fs::metadata(&document).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&document, rights.clone()).unwrap();
        let before = (fs::read(&document).unwrap(), FileStamp::of(&document).unwrap());

        desk.print(2).await.unwrap();

        let after = (fs::read(&document).unwrap(), FileStamp::of(&document).unwrap());
        assert!(before == after, "the file is the same");
        assert_eq!(desk.work_files(), Vec::<String>::new());
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false);
        fs::set_permissions(&document, rights).unwrap();
    }
}

mutool_test! {
    async fn one_print_makes_one_copy_for_all_pages() {
        let mut paper = Paper::new(5);
        paper.text(3, "line", BOX, SLOVAK);
        let desk = Desk::with(paper);
        let seen = Mutex::new(Vec::new());
        let look = |_| seen.lock().unwrap().push(desk.copies());
        desk.print_then(&desk.document(), 5, look).await.unwrap();
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen.iter().map(Vec::len).collect::<Vec<_>>(), [1; 5]);
        assert_eq!(seen.iter().collect::<BTreeSet<_>>().len(), 1, "{seen:?}");
    }
}

mutool_test! {
    async fn a_file_with_a_look_in_each_field_or_no_form_needs_no_copy() {
        let mut with_look = Paper::new(1);
        let look = with_look.look(200, 30, "0 g 10 10 20 10 re f");
        let field = with_look.text(0, "drawn", BOX, "x");
        with_look.set(field, "AP", look);
        // An empty box with a look for "Yes" only: nothing is missing.
        let mark = with_look.drawing(10, 10, "0 g 2 2 6 6 re f", dictionary! {});
        let looks = dictionary! { "N" => dictionary! { "Yes" => mark } };
        let keys = dictionary! { "FT" => "Btn", "AS" => "Off", "AP" => looks };
        with_look.field(0, "check", [10, 100, 20, 110], keys);
        for paper in [Paper::new(1), with_look] {
            let desk = Desk::with(paper);
            let seen = Mutex::new(Vec::new());
            let look = |_| seen.lock().unwrap().extend(desk.copies());
            desk.print_then(&desk.document(), 1, look).await.unwrap();
            assert_eq!(seen.into_inner().unwrap(), Vec::<String>::new());
        }
    }
}

mutool_test! {
    async fn a_cancelled_print_leaves_no_copy_and_no_picture_of_unsaved_values() {
        let desk = Desk::with(every_field());
        // The copy with the pending items, as the Print window makes it.
        let pending = desk.work.path().join("print-1.pdf");
        fs::copy(desk.document(), &pending).unwrap();
        let drawn = Mutex::new(Vec::new());
        let stop = |page| {
            drawn.lock().unwrap().push(page);
            if page == 2 {
                desk.state.cancellation.cancel(JOB);
            }
        };
        let printed = desk.print_then(&pending, 5, stop).await;
        assert!(matches!(printed, Err(AppError::Cancelled)), "{printed:?}");
        assert_eq!(drawn.into_inner().unwrap(), [1, 2]);
        assert_eq!(desk.work_files(), ["print-1.pdf"]);
        assert_eq!(names(desk.cache.path()), Vec::<String>::new());
    }
}

mutool_test! {
    async fn a_picture_from_before_the_looks_is_not_used_again() {
        let desk = Desk::with(every_field());
        // The name that the app gave to page 1 until plan 177 A6: the first
        // 12 bytes of SHA-256 over "<SHA-256 of the file>|<page>|<dpi>".
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let file = hex(&Sha256::digest(fs::read(desk.document()).unwrap()));
        let key = [file.as_bytes(), b"|", &0u32.to_le_bytes(), b"|", &DPI.to_le_bytes()].concat();
        let old = desk.cache.path().join(format!("{}.png", hex(&Sha256::digest(key)[..12])));
        fs::write(&old, "an old picture").unwrap();

        let printed = desk.print(1).await.unwrap();

        assert_ne!(Path::new(&printed[0]), old);
        assert!(ink(&open(&printed[0]), BOX) > 100);
    }
}

mutool_test! {
    async fn a_second_print_comes_from_the_cache_of_the_users_file() {
        let desk = Desk::with(every_field());
        let first = desk.print(2).await.unwrap();
        let seen = Mutex::new(Vec::new());
        let look = |_| seen.lock().unwrap().extend(desk.copies());
        let second = desk.print_then(&desk.document(), 2, look).await.unwrap();
        assert_eq!(first, second);
        assert_eq!(seen.into_inner().unwrap(), Vec::<String>::new());
    }
}

mutool_test! {
    async fn a_letter_that_no_font_has_prints_as_a_question_mark() {
        // An Arabic letter must join its neighbours, which the look writer
        // cannot do. Save to send refuses the file; paper cannot wait.
        let [with, marked] = ["Číslo \u{0628} 7", "Číslo ? 7"].map(|value| {
            let mut paper = Paper::new(1);
            paper.text(0, "line", BOX, value);
            Desk::with(paper)
        });
        let printed = with.printed(1).await;
        let expected = marked.printed(1).await;
        assert_eq!(difference(&expected[0], &printed[0]), 0.0);
        assert!(ink(&expected[0], BOX) > 100);
    }
}

mutool_test! {
    async fn a_form_with_500_fields_prints_each_value() {
        let mut paper = Paper::new(5);
        for field in 0..500 {
            let (row, column) = (field % 100 / 10, field % 10);
            let (x, y) = (5 + column * 29, 30 + row * 16);
            let name = format!("f{field}");
            paper.text(field as usize / 100, &name, [x, y, x + 27, y + 14], "Žľ");
        }
        let desk = Desk::with(paper);
        let printed = desk.printed(5).await;
        for (page, picture) in printed.iter().enumerate() {
            for field in 0..100 {
                let (x, y) = (5 + field % 10 * 29, 30 + field / 10 * 16);
                let dark = ink(picture, [x, y, x + 27, y + 14]);
                assert!(dark > 20, "page {page}, field {field}: {dark}");
            }
        }
    }
}

mutool_test! {
    async fn a_file_that_the_app_cannot_read_prints_as_mutool_draws_it() {
        let mut paper = Paper::new(1);
        paper.text(0, "line", BOX, "plain");
        // Deeper than `pdf_guard` lets through.
        let deep = (0..300).fold(Object::Null, |inner, _| Object::Array(vec![inner]));
        paper.doc.add_object(deep);
        let desk = Desk::with(paper);
        let printed = desk.printed(1).await;
        let expected = desk.by_mutool(&desk.document(), 0).await;
        assert_eq!(difference(&expected, &printed[0]), 0.0);
        assert_eq!(desk.work_files(), Vec::<String>::new());
    }
}

mutool_test! {
    async fn a_file_with_a_limit_prints_and_a_locked_one_asks_for_its_password() {
        let mut paper = Paper::new(1);
        paper.text(0, "line", BOX, SLOVAK);
        let desk = Desk::with(paper);
        let plain = desk.printed(1).await;
        for (password, opens) in [("", true), ("secret", false)] {
            let locked = desk.files.path().join("locked.pdf");
            let mut args: Vec<String> = ["--encrypt", password, "owner", "256", "--modify=none", "--"]
                .map(String::from)
                .to_vec();
            args.extend([&desk.document(), &locked].map(|path| path.display().to_string()));
            let spec = SidecarRunSpec {
                name: "qpdf".into(), args, stdin: None, timeout: None, cancellation: None,
            };
            desk.state.sidecar_mgr.run(spec).await.unwrap();
            let printed = desk.print_then(&locked, 1, |_| {}).await;
            if opens {
                assert_eq!(difference(&plain[0], &open(&printed.unwrap()[0])), 0.0);
            } else {
                assert!(matches!(printed, Err(AppError::PasswordRequired)), "{printed:?}");
            }
            assert_eq!(desk.work_files(), Vec::<String>::new());
        }
    }
}
