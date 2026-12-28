//! Plan 177 A6, controller call 1: Ghostscript ends with success for a file
//! that it could not read, and writes a PDF with fewer pages or with an empty
//! page. The app compares the result with the input before it keeps it.
//!
//! Oracles: invariant I5 ("a tool never says success for a result that lost
//! pages"), and the number of pages that a test puts into its file. The tests
//! run the real Ghostscript, so they need `--features sidecar-tests`.
use crate::app_state::AppState;
use crate::commands::compress::{compress_pdf, CompressArgs, CompressionPresetDto};
use crate::commands::optimize::{optimize_pdf, OptimizeArgs};
use crate::error::{AppError, AppResult};
use crate::services::flatten::paper_tests::Paper;
use crate::services::pdf_guard::load_guarded;
use crate::services::whole_result::check_whole;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
const USERS_BYTES: &[u8] = b"the user's own file";

macro_rules! ghostscript_test {
    ($(#[$doc:meta])* async fn $name:ident() $body:block) => {
        $(#[$doc])*
        #[tokio::test]
        #[cfg_attr(
            not(feature = "sidecar-tests"),
            ignore = "needs the real Ghostscript; --features sidecar-tests"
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
    fn new() -> Self {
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

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.files.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Compress into a file over `USERS_BYTES`, and the PDF/A step of
    /// Ghostscript, whose callers give it a new file. Both at the same time.
    async fn both(&self, input: &Path) -> [(&'static str, PathBuf, AppResult<()>); 2] {
        let compressed = self.file("compressed.pdf", USERS_BYTES);
        let archived = self.files.path().join("archived.pdf");
        let _ = std::fs::remove_file(&archived);
        let (compress, archive) = tokio::join!(
            compress_pdf(&self.state, compress_args(input, &compressed)),
            self.state.gs.convert_to_pdfa(input, &archived, 2, None),
        );
        [
            ("Compress", compressed, compress.map(|_| ())),
            ("PDF/A", archived, archive),
        ]
    }

    fn assert_no_work_files(&self, name: &str) {
        let left = std::fs::read_dir(self.work.path()).unwrap().count();
        assert_eq!(left, 0, "{name}: a stage file stays");
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn compress_args(input: &Path, output: &Path) -> CompressArgs {
    CompressArgs {
        input: text(input),
        output: text(output),
        preset: CompressionPresetDto::Recommended,
        job_id: "whole-compress".into(),
        custom_quality: None,
        custom_dpi: None,
        color_dpi: None,
        gray_dpi: None,
        mono_dpi: None,
        color_mode: None,
        filter: None,
        downsample: None,
        remove_exif: None,
    }
}

/// Optimize with PDF/A as its only step.
fn archive_args(input: &Path, output: &Path) -> OptimizeArgs {
    OptimizeArgs {
        input: text(input),
        output: text(output),
        linearize: false,
        remove_unused: false,
        subset_fonts: false,
        object_streams: false,
        strip_metadata: false,
        flatten_annotations: false,
        remove_form_data: false,
        make_searchable_ocr: None,
        convert_pdfa: Some(2),
        job_id: "whole-archive".into(),
        subset_min_percent: None,
        object_streams_level: None,
        strip_metadata_fields: None,
        flatten_include_forms: None,
        ocr_dpi: None,
        pdfa_engine: None,
    }
}

/// A file with `pages` pages, each with the word "page", after `change`.
fn paper(pages: usize, change: impl FnOnce(&mut Document)) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("paper.pdf");
    Paper::new(pages).save(&path);
    let mut doc = load_guarded(&path).unwrap();
    change(&mut doc);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn page_id(doc: &Document, page: u32) -> ObjectId {
    doc.get_pages()[&page]
}

fn page_tree(doc: &mut Document) -> &mut lopdf::Dictionary {
    let tree = doc.catalog().unwrap().get(b"Pages").unwrap();
    let tree = tree.as_reference().unwrap();
    doc.get_object_mut(tree).unwrap().as_dict_mut().unwrap()
}

/// The content of page 2 is a compressed stream with these bytes.
fn second_page_content(bytes: Vec<u8>) -> Vec<u8> {
    paper(3, |doc| {
        let content = doc.get_page_contents(page_id(doc, 2))[0];
        let stream = Stream::new(dictionary! { "Filter" => "FlateDecode" }, bytes);
        doc.set_object(content, stream);
    })
}

/// A long drawing, compressed.
fn drawing() -> Vec<u8> {
    let content: String = (0..300)
        .map(|i| format!("{} {} 5 5 re f\n", i * 7 % 290, i * 13 % 190))
        .collect();
    let mut stream = Stream::new(dictionary! {}, content.into_bytes());
    stream.compress().unwrap();
    assert!(stream.dict.has(b"Filter"));
    stream.content
}

fn first_part(bytes: &[u8], percent: usize) -> Vec<u8> {
    bytes[..bytes.len() * percent / 100].to_vec()
}

/// The page 2 draws one form, and the form is a compressed stream with these
/// bytes.
fn second_page_with_a_form(bytes: Vec<u8>) -> Vec<u8> {
    paper(3, |doc| {
        let form = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Form", "Filter" => "FlateDecode",
                "BBox" => vec![0.into(), 0.into(), 300.into(), 200.into()],
            },
            bytes,
        ));
        let page = page_id(doc, 2);
        let content = doc.get_page_contents(page)[0];
        doc.set_object(content, Stream::new(dictionary! {}, b"/Fm Do".to_vec()));
        let page = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
        let forms = dictionary! { "Fm" => form };
        page.set("Resources", dictionary! { "XObject" => forms });
    })
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(FIXTURES).join(name)).unwrap()
}

/// A name, the file and the key of the answer.
type Damaged = (&'static str, Vec<u8>, &'static str);

fn damaged() -> Vec<Damaged> {
    [damaged_files(), damaged_pages(), locked_files()].concat()
}

/// The file does not open.
fn damaged_files() -> Vec<Damaged> {
    let whole = paper(5, |_| {});
    let mut junk = b"%PDF-1.7\n".to_vec();
    junk.extend((0..4000u32).map(|i| (i * 37 + 11) as u8));
    vec![
        ("zero bytes", Vec::new(), "pdf_corrupted"),
        ("a text", b"This is no PDF.\n".repeat(20), "pdf_corrupted"),
        ("junk after the header", junk, "pdf_corrupted"),
        ("half a file", first_part(&whole, 50), "pdf_corrupted"),
        (
            "half a long file",
            first_part(&fixture("pdfs/large.pdf"), 50),
            "pdf_corrupted",
        ),
        ("no end", first_part(&whole, 90), "pdf_corrupted"),
    ]
}

/// The file opens, and Ghostscript loses a page or the content of one.
fn damaged_pages() -> Vec<Damaged> {
    vec![
        (
            "a page that is not there",
            paper(3, |doc| {
                let page = page_id(doc, 3);
                doc.objects.remove(&page);
            }),
            "pages_unreadable",
        ),
        (
            "no page at all",
            paper(3, |doc| page_tree(doc).set("Kids", Vec::<Object>::new())),
            "pages_unreadable",
        ),
        // Ghostscript loses this page and the page after it.
        (
            "a page with no /Type",
            paper(3, |doc| {
                let page = page_id(doc, 2);
                let page = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
                page.remove(b"Type");
            }),
            "pages_unreadable",
        ),
        (
            "content that is junk",
            second_page_content(vec![0x55; 300]),
            "pages_unreadable",
        ),
        (
            "content that stops at once",
            second_page_content(drawing()[..12].to_vec()),
            "pages_unreadable",
        ),
        (
            "a form that stops at once",
            second_page_with_a_form(drawing()[..12].to_vec()),
            "pages_unreadable",
        ),
    ]
}

fn locked_files() -> Vec<Damaged> {
    vec![
        (
            "a file with a password",
            fixture("pdfs/password-open.pdf"),
            "password_required",
        ),
        (
            "a signed file with a password",
            fixture("signed/pyhanko-encrypted-password.pdf"),
            "password_required",
        ),
    ]
}

ghostscript_test! {
    /// Input: each damaged file, and a file of the user at the target.
    /// Expected: an error that names the cause, the file of the user byte for
    /// byte (or no file where there was none), and no stage file.
    async fn a_damaged_pdf_never_becomes_an_empty_success() {
        let desk = Desk::new();
        let mut wrong = Vec::new();
        for (name, bytes, key) in damaged() {
            let input = desk.file("input.pdf", &bytes);
            for (tool, target, outcome) in desk.both(&input).await {
                let answer = outcome.map_or_else(|error| error.key(), |()| "ok");
                if answer != key {
                    wrong.push(format!("{tool}, {name}: {answer}, expected {key}"));
                }
                let left = std::fs::read(&target).ok();
                let before = (tool == "Compress").then(|| USERS_BYTES.to_vec());
                if left != before {
                    wrong.push(format!("{tool}, {name}: the target changed"));
                }
            }
            desk.assert_no_work_files(name);
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

ghostscript_test! {
    /// The same through Optimize with PDF/A as its only step.
    async fn optimize_refuses_a_damaged_pdf_and_keeps_the_users_file() {
        let desk = Desk::new();
        let input = desk.file("input.pdf", &second_page_content(vec![0x55; 300]));
        let target = desk.file("archived.pdf", USERS_BYTES);

        let outcome = optimize_pdf(&desk.state, archive_args(&input, &target)).await;

        assert!(matches!(outcome, Err(AppError::PagesUnreadable)), "{outcome:?}");
        assert_eq!(std::fs::read(&target).unwrap(), USERS_BYTES);
        desk.assert_no_work_files("optimize");
    }
}

/// Files that a reader shows whole, with their number of pages.
fn whole() -> Vec<(&'static str, Vec<u8>, usize)> {
    let count = |count: i64| paper(5, move |doc| page_tree(doc).set("Count", count));
    vec![
        ("five pages", paper(5, |_| {}), 5),
        ("fifty pages", fixture("pdfs/large.pdf"), 50),
        ("/Count is too high", count(9), 5),
        ("/Count is too low", count(2), 5),
        ("/Count is zero", count(0), 5),
        ("/Count is below zero", count(-1), 5),
        (
            "one page twice",
            paper(2, |doc| {
                let first = page_id(doc, 1);
                let tree = page_tree(doc);
                let kids = tree.get_mut(b"Kids").unwrap();
                kids.as_array_mut().unwrap().push(first.into());
                tree.set("Count", 3);
            }),
            3,
        ),
        (
            "pages with no content",
            paper(3, |doc| {
                for page in [page_id(doc, 1), page_id(doc, 3)] {
                    let page = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
                    page.remove(b"Contents");
                }
            }),
            3,
        ),
        (
            "an empty stream as content",
            second_page_content(vec![0x78, 0x9c, 0x03, 0, 0, 0, 0, 0x01]),
            3,
        ),
        (
            "content with a wrong checksum",
            second_page_content({
                let mut content = drawing();
                *content.last_mut().unwrap() ^= 0xff;
                content
            }),
            3,
        ),
        (
            "a limit on changes",
            fixture("pdfs/password-permission.pdf"),
            1,
        ),
    ]
}

ghostscript_test! {
    /// Input: files that a reader shows whole. Expected: Compress and PDF/A
    /// write a file with each page.
    async fn ghostscript_output_has_all_pages() {
        let desk = Desk::new();
        let mut wrong = Vec::new();
        for (name, bytes, pages) in whole() {
            let input = desk.file("input.pdf", &bytes);
            for (tool, target, outcome) in desk.both(&input).await {
                match outcome {
                    Err(error) => wrong.push(format!("{tool}, {name}: {error}")),
                    Ok(()) => {
                        let written = load_guarded(&target).unwrap().get_pages().len();
                        if written != pages {
                            wrong.push(format!("{tool}, {name}: {written} of {pages} pages"));
                        }
                    }
                }
            }
            desk.assert_no_work_files(name);
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

fn pdfs_in(folder: &Path) -> Vec<PathBuf> {
    let files = walkdir::WalkDir::new(folder).into_iter();
    let files = files.map(|entry| entry.unwrap().into_path());
    files
        .filter(|path| path.extension().is_some_and(|kind| kind == "pdf"))
        .collect()
}

ghostscript_test! {
    /// The false alarm. Input: each PDF of the repository. Expected: each one
    /// that opens goes through Compress and PDF/A; the two files with a
    /// password ask for it.
    async fn each_pdf_of_the_repository_that_opens_goes_through() {
        let desk = Desk::new();
        let files = pdfs_in(Path::new(FIXTURES));
        assert!(files.len() >= 24, "{} files", files.len());
        let mut wrong = Vec::new();
        for file in files {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let locked = ["password-open.pdf", "pyhanko-encrypted-password.pdf"];
            let expected = if locked.contains(&name.as_str()) { "password_required" } else { "ok" };
            for (tool, _, outcome) in desk.both(&file).await {
                let answer = outcome.map_or_else(|error| error.key(), |()| "ok");
                println!("{tool} | {name} | {answer}");
                if answer != expected {
                    wrong.push(format!("{tool}, {name}: {answer}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

ghostscript_test! {
    /// Input: a good and a damaged file, and a run that the user cancelled.
    /// Expected: "cancelled" for both, never the answer of the check.
    async fn a_cancelled_run_says_cancelled_also_for_a_damaged_file() {
        let desk = Desk::new();
        for (name, bytes) in [("good", paper(2, |_| {})), ("damaged", b"junk".to_vec())] {
            let input = desk.file("input.pdf", &bytes);
            let output = desk.files.path().join("cancelled.pdf");
            let token = CancellationToken::new();
            token.cancel();

            let outcome = desk
                .state
                .gs
                .convert_to_pdfa(&input, &output, 2, Some(token))
                .await;

            assert!(matches!(outcome, Err(AppError::Cancelled)), "{name}: {outcome:?}");
            assert!(!output.exists(), "{name}: a file stays");
        }
    }
}

ghostscript_test! {
    /// A caller of the wrapper that names a path of its own gets no file when
    /// the check refuses the result.
    async fn a_refused_result_leaves_no_file_at_the_output() {
        let desk = Desk::new();
        let input = desk.file("input.pdf", &second_page_content(vec![0x55; 300]));
        let output = desk.files.path().join("refused.pdf");

        let outcome = desk.state.gs.convert_to_pdfa(&input, &output, 2, None).await;

        assert!(outcome.is_err(), "{outcome:?}");
        assert!(!output.exists(), "the refused file stays");
    }
}

ghostscript_test! {
    /// A percent sign in the name of the output is a page number for
    /// Ghostscript, unless it is written twice.
    async fn a_percent_sign_in_the_output_name_stays() {
        let desk = Desk::new();
        let input = desk.file("input.pdf", &paper(2, |_| {}));
        let output = desk.files.path().join("100%d done.pdf");

        desk.state.gs.convert_to_pdfa(&input, &output, 2, None).await.unwrap();

        assert_eq!(load_guarded(&output).unwrap().get_pages().len(), 2);
    }
}

/// The check alone, with no Ghostscript, so it runs in each `cargo test`.
/// Input: three pages. Expected: the same three pages are a whole result; two
/// pages, half of a file and an empty file are not.
#[test]
fn a_result_that_lost_a_page_or_does_not_open_is_no_result() {
    let folder = tempfile::tempdir().unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = folder.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let three = paper(3, |_| ());
    let input = file("input.pdf", &three);

    check_whole(&input, 3, &file("same.pdf", &three)).unwrap();
    for (name, bytes) in [
        ("two pages", paper(2, |_| ())),
        ("half", first_part(&three, 50)),
        ("empty", Vec::new()),
    ] {
        let answer = check_whole(&input, 3, &file("result.pdf", &bytes));
        assert!(
            matches!(answer, Err(AppError::PagesUnreadable)),
            "{name}: {answer:?}"
        );
    }
}
