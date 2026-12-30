//! Plan 177 A6, part N: the choice of the metadata fields and OCR as parts of
//! Optimize. The expected values come from the labels of the options and from
//! PDF 32000-1 (14.3.2 and 14.3.3).
use super::option_proof_tests::{optimize, pages, pdf_a_part, real_test, Desk};
use super::removed_page_tests::unpacked;
use crate::commands::optimize::{estimate_optimize, optimize_pdf, EstimateArgs, OptimizeArgs};
use crate::commands::optimize::{OptimizeOptions, OptimizeResult};
use crate::error::{AppError, AppResult};
use crate::pipeline::dag::NodeKind;
use crate::services::metadata::MetadataField;
use crate::services::ocr_languages::OcrLanguageStore;
use crate::services::page_content::tests::{document, text_page};
use crate::services::pdf_editor::merge_pdfs;
use crate::services::pdf_guard::load_guarded;
use crate::util::job_progress::JobProgressEvent;
use lopdf::{decode_text_string, dictionary, text_string};
use lopdf::{IncrementalDocument, Object, Stream};
use std::path::Path;
use std::sync::{Arc, Mutex};

const SCAN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/pdfs/scanned.pdf"
);

/// Title, author and company in `/Info`, the author in an XMP too, and an old
/// revision with another author.
fn written_by_jana(desk: &Desk) -> String {
    let mut doc = pages(&[(200, 200, "0 0 50 50 re f")]);
    let xmp = "<x:xmpmeta><dc:creator><rdf:li>Jana Mala</rdf:li></dc:creator></x:xmpmeta>";
    let of_xmp = dictionary! { "Type" => "Metadata", "Subtype" => "XML" };
    let xmp = doc.add_object(Stream::new(of_xmp, xmp.into()));
    doc.catalog_mut().unwrap().set("Metadata", xmp);
    let old = doc.add_object(dictionary! { "Author" => Object::string_literal("Peter Stary") });
    doc.trailer.set("Info", old);
    let first = desk.save("first.pdf", &mut doc);
    let (bytes, written) = (
        std::fs::read(&first).unwrap(),
        load_guarded(Path::new(&first)),
    );
    let mut newer = IncrementalDocument::create_from(bytes, written.unwrap());
    let info = newer.new_document.add_object(dictionary! {
        "Title" => text_string("Zmluva č. 5"), "Author" => Object::string_literal("Jana Mala"),
        "Company" => Object::string_literal("Secret Ltd"),
    });
    newer.new_document.trailer.set("Info", info);
    newer.save(desk.at("in.pdf")).unwrap();
    desk.text("in.pdf")
}

/// Is `part` in the file, plain or in UTF-16, also inside a packed stream?
fn holds(path: &Path, part: &str) -> bool {
    let bytes = unpacked(path);
    let wide: Vec<u8> = part.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let is_there = |way: &[u8]| bytes.windows(way.len()).any(|at| at == way);
    is_there(part.as_bytes()) || is_there(&wide)
}

fn info(path: &Path, name: &str) -> Option<String> {
    let doc = load_guarded(path).unwrap();
    let info = doc.trailer.get_deref(b"Info", &doc).ok()?.as_dict().ok()?;
    let value = info.get_deref(name.as_bytes(), &doc).ok()?;
    Some(decode_text_string(value).unwrap())
}

/// Every field except the title goes.
fn all_but_the_title() -> OptimizeOptions {
    let all = MetadataField::ALL.into_iter();
    OptimizeOptions {
        remove_metadata: all.filter(|field| *field != MetadataField::Title).collect(),
        ..OptimizeOptions::default()
    }
}

/// The tool and the step write the same.
#[tokio::test]
async fn a_kept_metadata_field_stays_and_a_removed_one_is_nowhere() {
    let desk = Desk::new();
    let input = written_by_jana(&desk);
    assert!(holds(Path::new(&input), "Peter Stary"), "the old revision");

    let of_tool = optimize(&desk, &input, all_but_the_title()).await;
    let options = all_but_the_title();
    let of_step = desk.step(NodeKind::Optimize { options }, &input).await;

    for result in [&of_tool, &of_step[0]] {
        assert_eq!(info(result, "Title").as_deref(), Some("Zmluva č. 5"));
        assert_eq!(info(result, "Author"), None);
        for gone in ["Jana Mala", "Peter Stary", "Secret Ltd", "xmpmeta"] {
            assert!(!holds(result, gone), "{gone} in {}", result.display());
        }
    }
}

real_test! {
    /// The clean-up comes before the conversion: the author is gone and the
    /// result is a PDF/A. Ghostscript writes its own producer and dates.
    async fn a_pdf_a_with_removed_metadata_is_still_a_pdf_a() {
        let desk = Desk::new();
        let input = written_by_jana(&desk);

        let options = OptimizeOptions { convert_pdfa: Some(2), ..all_but_the_title() };
        let result = optimize(&desk, &input, options).await;

        assert_eq!(pdf_a_part(&result), Some(2));
        assert_eq!(info(&result, "Title").as_deref(), Some("Zmluva č. 5"));
        for gone in ["Jana Mala", "Peter Stary", "Secret Ltd"] {
            assert!(!holds(&result, gone), "{gone}");
        }
    }
}

// ---- OCR ----

fn with_ocr(language: &str) -> OptimizeOptions {
    OptimizeOptions {
        ocr_language: Some(language.into()),
        ..OptimizeOptions::default()
    }
}

async fn run(desk: &Desk, input: &str, options: OptimizeOptions) -> AppResult<OptimizeResult> {
    let args = OptimizeArgs {
        input: input.into(),
        output: desk.text("out.pdf"),
        options,
        job_id: "optimize".into(),
    };
    optimize_pdf(&desk.state, args).await
}

/// An app with a real page cache and the English file of the setup.
async fn desk_with_cache() -> Desk {
    let mut desk = Desk::new();
    let pool = crate::persistence::db::create_pool(&desk.at("cache.db"))
        .await
        .unwrap();
    crate::persistence::db::run_migrations(&pool).await.unwrap();
    desk.state.pool = pool;
    desk
}

/// The words of the file as mutool reads them.
async fn words(desk: &Desk, path: &Path) -> String {
    desk.state.mupdf.extract_text(path).await.unwrap()
}

real_test! {
    /// Input: a scan with no text. Expected: the tool, the step and a PDF/A all
    /// have words that a search finds.
    async fn optimize_ocr_adds_text_that_can_be_found() {
        let desk = desk_with_cache().await;
        assert_eq!(words(&desk, Path::new(SCAN)).await.trim(), "");

        let read = run(&desk, SCAN, with_ocr("eng")).await.unwrap();
        let of_step = desk.step(NodeKind::Optimize { options: with_ocr("eng") }, SCAN).await;
        let as_pdf_a = OptimizeOptions { convert_pdfa: Some(2), ..with_ocr("eng") };
        let of_tool = words(&desk, &desk.at("out.pdf")).await;
        run(&desk, SCAN, as_pdf_a).await.unwrap();

        assert_eq!(read.ocr_pages, 1);
        // The scan says "Ľubomír Šťastný, Čadca"; English has no carons.
        assert!(of_tool.contains("Cadca"), "{of_tool}");
        assert_eq!(words(&desk, &of_step[0]).await, of_tool);
        assert_eq!(pdf_a_part(&desk.at("out.pdf")), Some(2));
        let of_pdf_a = words(&desk, &desk.at("out.pdf")).await;
        assert!(of_pdf_a.contains("Cadca"), "{of_pdf_a}");
    }
}

/// An app whose language folder holds English only. The file is no real one, so
/// a test that starts Tesseract fails.
fn desk_with_english() -> Desk {
    let mut desk = Desk::new();
    let bundled = desk.at("languages");
    std::fs::create_dir(&bundled).unwrap();
    std::fs::write(bundled.join("eng.traineddata"), "data").unwrap();
    let languages = OcrLanguageStore::new(bundled, None);
    desk.state = desk.state.with_ocr_languages(languages);
    desk
}

/// The rule of the OCR tool: a page with text stays. No page is a scan here, so
/// there is nothing to read and the run goes on.
#[tokio::test]
async fn ocr_leaves_a_document_with_text_as_it_is() {
    let desk = desk_with_english();
    let input = desk.save("in.pdf", &mut document(vec![text_page()]));

    let result = run(&desk, &input, with_ocr("eng")).await.unwrap();

    assert_eq!(result.ocr_pages, 0);
    assert_eq!(
        std::fs::read(desk.at("out.pdf")).unwrap(),
        std::fs::read(&input).unwrap()
    );
}

/// Before any work: no output and no work folder.
#[tokio::test]
async fn a_missing_ocr_language_stops_the_run_first() {
    let desk = desk_with_english();
    let options = with_ocr("eng+slk");

    let of_tool = run(&desk, SCAN, options.clone()).await.unwrap_err();
    let of_step = desk
        .run_step(NodeKind::Optimize { options }, &[SCAN.into()])
        .await;

    let names_slk = matches!(&of_tool, AppError::OcrLanguageMissing { detail } if detail == "slk");
    assert!(names_slk, "{of_tool:?}");
    assert_eq!(of_step.errors[0].error.key, "ocr_language_missing");
    assert!(!desk.at("out.pdf").exists());
    assert_eq!(desk.work_files(), 0);
}

/// The estimate says that OCR is not in it, so it must not need a language.
#[tokio::test]
async fn the_estimate_leaves_ocr_out() {
    let desk = desk_with_english();
    let args = EstimateArgs {
        input: SCAN.into(),
        options: with_ocr("eng"),
    };

    let estimate = estimate_optimize(&desk.state, args).await.unwrap();

    assert_eq!(
        estimate.estimated_bytes,
        std::fs::metadata(SCAN).unwrap().len()
    );
}

real_test! {
    /// Input: three scans. The user stops the run when the first page is done.
    /// Expected: the job showed one page of three, and no file is left.
    async fn a_stop_during_the_ocr_leaves_no_file() {
        let mut desk = desk_with_cache().await;
        let input = desk.at("in.pdf");
        merge_pdfs(&[SCAN.into(), SCAN.into(), SCAN.into()], &input, |_| Ok(())).unwrap();
        let shares: Arc<Mutex<Vec<f32>>> = Arc::default();
        let (sink, registry) = (shares.clone(), desk.state.cancellation.clone());
        desk.state = desk.state.with_job_events(Arc::new(move |event| {
            if let JobProgressEvent::Progress { ratio, .. } = event {
                sink.lock().unwrap().push(ratio);
                registry.cancel("optimize");
            }
        }));

        let stopped = run(&desk, &desk.text("in.pdf"), with_ocr("eng")).await;

        assert!(matches!(stopped, Err(AppError::Cancelled)), "{stopped:?}");
        let first = *shares.lock().unwrap().first().unwrap();
        assert!((first - 1.0 / 3.0).abs() < 0.01, "{first}");
        assert!(!desk.at("out.pdf").exists());
        assert_eq!(desk.work_files(), 0);
    }
}
