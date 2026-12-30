//! Plan 177 A4, part O: OCR of the open document, from the page choice to the
//! written file. The tests of the first part read their words from the OCR
//! cache, so they need no sidecar. The tests of the second part run the real
//! mutool and Tesseract.
use super::*;
use crate::persistence::db;
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineNode};
use crate::pipeline::executor::run_pipeline;
use crate::pipeline::run_outputs::RunOutputs;
use crate::services::drawn_file::DrawnFile;
use crate::services::ocr_engine::{OcrBackendCapabilities, OcrBackendFuture};
use crate::services::ocr_languages::{OcrLanguageStore, EXTRA_DIR};
use crate::services::page_content::tests::{document, page, scan, text_page, Page};
use crate::services::text_edit::extract_runs;
use crate::util::progress::ProgressReporter;

const TEXT_OF_TEXT_PAGE: &str = "typed words";

struct App {
    dir: tempfile::TempDir,
    state: AppState,
}

async fn app() -> App {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("work")).unwrap();
    let pool = db::create_pool(&dir.path().join("cache.db")).await.unwrap();
    db::run_migrations(&pool).await.unwrap();
    let state = AppState::new(pool)
        .with_work_root(dir.path().join("work"))
        .with_ocr_languages(OcrLanguageStore::bundled_only());
    App { dir, state }
}

type Progress = Arc<Mutex<Vec<(u32, u32)>>>;

impl App {
    fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn write(&self, name: &str, pages: Vec<Page>) -> PathBuf {
        let path = self.file(name);
        document(pages).save(&path).unwrap();
        path
    }

    /// The key that a run with the languages of `options` looks for now.
    fn key(&self, pdf: &Path, page: u32) -> OcrCacheKey {
        self.key_of(pdf, page, &options(OcrPages::All))
    }

    fn key_of(&self, pdf: &Path, page: u32, options: &OcrOptions) -> OcrCacheKey {
        let backend = OcrBackends::of(&self.state, options.engine).primary;
        let engine = cache_engine(backend.as_ref(), options).unwrap();
        page_cache_key(&sha256_file(pdf).unwrap(), page, &engine, options)
    }

    /// Puts one word for each `(page, word)` into the OCR cache of `pdf`.
    async fn cache(&self, pdf: &Path, words: &[(u32, &str)]) {
        self.cache_for(pdf, &options(OcrPages::All), words).await;
    }

    async fn cache_for(&self, pdf: &Path, options: &OcrOptions, words: &[(u32, &str)]) {
        for (page, word) in words {
            let key = self.key_of(pdf, *page, options);
            let cached = CachedOcrPage {
                hocr: words_to_hocr(&[word_at(word, [500, 1500, 900, 1600])]),
                pixel_width: 2500,
                pixel_height: 3333,
            };
            ocr_cache::put(&self.state.pool, &key, &cached)
                .await
                .unwrap();
        }
    }

    /// True when Tesseract read page 0 of `pdf` to its end.
    async fn has_cached_page(&self, pdf: &Path) -> bool {
        let cached = ocr_cache::get(&self.state.pool, &self.key(pdf, 0))
            .await
            .unwrap();
        cached.is_some()
    }

    async fn ocr(&self, input: &Path, output: &Path, pages: OcrPages) -> AppResult<OcrResult> {
        self.ocr_with_progress(input, output, pages).await.0
    }

    async fn ocr_with_progress(
        &self,
        input: &Path,
        output: &Path,
        pages: OcrPages,
    ) -> (AppResult<OcrResult>, Vec<(u32, u32)>) {
        let seen = Progress::default();
        let sink = seen.clone();
        let result = run_ocr(&self.state, args(input, output, pages), move |progress| {
            sink.lock().unwrap().push((progress.done, progress.total));
        })
        .await;
        let seen = seen.lock().unwrap().clone();
        (result, seen)
    }

    /// The files that the OCR step of the Pipeline makes of `input`.
    async fn step(&self, input: &Path, options: &OcrOptions) -> Vec<PathBuf> {
        let kind = NodeKind::Ocr {
            engine: options.engine,
            language: options.language.clone(),
            dpi: options.dpi,
            output: options.output,
        };
        let id = "ocr".into();
        let pipeline = Pipeline {
            nodes: vec![PipelineNode { id, kind }],
            edges: Vec::new(),
        };
        let inputs = [input.to_path_buf()];
        let (sender, _receiver) = tokio::sync::mpsc::channel(8);
        let reporter = ProgressReporter::new("ocr".into(), sender);
        let outputs = RunOutputs::new(&pipeline, &inputs);
        let stop = CancellationToken::new();
        let stamps = Default::default();
        run_pipeline(
            &self.state,
            &pipeline,
            &inputs,
            &reporter,
            stop,
            &outputs,
            &stamps,
        )
        .await
        .unwrap()
    }

    /// The page rasters are in a folder of the run; none stays.
    fn assert_no_work_folder(&self) {
        let left = std::fs::read_dir(self.file("work")).map_or(0, Iterator::count);
        assert_eq!(left, 0, "work folders left");
    }
}

fn options(pages: OcrPages) -> OcrOptions {
    OcrOptions {
        pages,
        ..Default::default()
    }
}

fn args(input: &Path, output: &Path, pages: OcrPages) -> OcrArgs {
    OcrArgs {
        input: input.display().to_string(),
        output: output.display().to_string(),
        options: options(pages),
        job_id: "run".into(),
    }
}

fn word_at(text: &str, bbox: [i32; 4]) -> WordBox {
    WordBox {
        text: text.into(),
        bbox,
        confidence: Some(95.0),
        paragraph_index: 0,
        line_index: 0,
        reading_order: 0,
    }
}

/// `(page, text)` of each text of the file, as Edit Text lists them.
fn texts(pdf: &Path) -> Vec<(u32, String)> {
    extract_runs(pdf)
        .unwrap()
        .into_iter()
        .map(|run| (run.page, run.text.trim().to_string()))
        .collect()
}

fn text(page: u32, word: &str) -> (u32, String) {
    (page, word.to_string())
}

// ---- With words from the cache ----

/// Input: one page with other words in the cache for each option. Expected:
/// the words of the option that the user chose, from the tool and from the
/// step of the Pipeline.
#[tokio::test]
async fn an_ocr_step_hands_on_each_option() {
    let app = app().await;
    let (scans, first) = (app.write("a.pdf", vec![scan()]), options(OcrPages::All));
    let wanted = [
        ("first", first.clone()),
        (
            "small",
            OcrOptions {
                dpi: 150,
                ..first.clone()
            },
        ),
        (
            "slovak",
            OcrOptions {
                language: "slk".into(),
                ..first.clone()
            },
        ),
        (
            "rapid",
            OcrOptions {
                engine: OcrEngine::RapidOcr,
                ..first
            },
        ),
    ];
    for (word, options) in &wanted {
        app.cache_for(&scans, options, &[(0, word)]).await;
    }

    for (word, options) in wanted {
        let made = app.step(&scans, &options).await;
        assert_eq!(texts(&made[0]), [text(0, word)]);
    }
}

/// "Searchable PDF", "PDF and text" and "Only the text".
#[tokio::test]
async fn an_ocr_step_gives_the_files_that_its_output_names() {
    let app = app().await;
    let scans = app.write("a.pdf", vec![scan()]);
    app.cache(&scans, &[(0, "word")]).await;
    for (output, ends) in OUTPUTS {
        let options = OcrOptions {
            output,
            ..options(OcrPages::All)
        };
        let made = app.step(&scans, &options).await;
        assert_eq!(ends_of(&made), ends);
        assert!(made.iter().all(|file| file.is_file()));
    }
}

#[tokio::test]
async fn ocr_writes_the_files_that_its_output_names() {
    let app = app().await;
    let scans = app.write("a.pdf", vec![scan()]);
    app.cache(&scans, &[(0, "word")]).await;
    for (output, ends) in OUTPUTS {
        let out = app.file("out.pdf");
        let mut args = args(&scans, &out, OcrPages::All);
        args.options.output = output;

        let result = run_ocr(&app.state, args, |_| ()).await.unwrap();

        let made: Vec<PathBuf> = result.output_paths.iter().map(PathBuf::from).collect();
        assert_eq!(ends_of(&made), ends);
        for file in made {
            std::fs::remove_file(file).unwrap();
        }
        assert!(!out.exists(), "a file that the result does not name");
    }
}

const OUTPUTS: [(OcrOutputMode, &[&str]); 3] = [
    (OcrOutputMode::SearchablePdf, &["pdf"]),
    (OcrOutputMode::PdfPlusText, &["pdf", "txt"]),
    (OcrOutputMode::TextOnly, &["txt"]),
];

fn ends_of(files: &[PathBuf]) -> Vec<String> {
    let ends = files.iter().map(|file| file.extension().unwrap());
    ends.map(|end| end.to_string_lossy().into_owned()).collect()
}

/// What a fake engine saw: the width of the picture and the page layout.
#[derive(Default)]
struct FakeEngine {
    seen: Mutex<Vec<(u32, u8)>>,
}

impl OcrBackend for FakeEngine {
    fn capabilities(&self) -> OcrBackendCapabilities {
        OcrBackendCapabilities {
            id: "fake",
            display_name: "Fake",
            supported_languages: vec!["eng".into()],
            supports_multi_language: false,
            provides_word_confidence: false,
        }
    }

    fn check_languages(&self, _lang: &str) -> AppResult<()> {
        Ok(())
    }

    fn files_code(&self, _lang: &str) -> AppResult<String> {
        Ok("0".into())
    }

    fn recognize<'a>(
        &'a self,
        image: &'a Path,
        _lang: &'a str,
        opts: &'a OcrRecognitionOptions,
    ) -> OcrBackendFuture<'a> {
        let (width, _) = read_png_dimensions(image).unwrap();
        self.seen.lock().unwrap().push((width, opts.psm));
        Box::pin(std::future::ready(Ok(Vec::new())))
    }
}

/// Input: one page of 12 points, read three times. Expected: 72 dpi is one
/// pixel for each point, 144 dpi two. A second run with another layout reads
/// the page again and does not take the words of the first one.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real mutool; --features sidecar-tests"
)]
async fn ocr_reads_with_the_engine_the_resolution_and_the_layout_of_the_user() {
    let app = app().await;
    let (pdf, engine) = (fixture("sample.pdf"), Arc::new(FakeEngine::default()));
    for (dpi, psm) in [(72, 3), (144, 3), (144, 6)] {
        let options = OcrOptions {
            dpi,
            psm,
            ..options(OcrPages::All)
        };
        let source = OcrSource {
            pdf: &pdf,
            rasters: app.dir.path(),
            pages: &[0],
        };
        let (counter, stop) = (PageCounter::new(1, |_| ()), CancellationToken::new());
        let (mupdf, pool) = (app.state.mupdf.clone(), app.state.pool.clone());
        let read =
            recognize_pdf_pages(source, counter, &options, mupdf, engine.clone(), pool, stop);
        read.await.unwrap();
    }
    assert_eq!(*engine.seen.lock().unwrap(), [(12, 3), (24, 3), (24, 6)]);

    // This PC may have no RapidOCR. The result then says so.
    let rapid = OcrBackends::of(&app.state, OcrEngine::RapidOcr);
    assert!(rapid.primary.capabilities().id == "rapidocr" || rapid.notice.is_some());
    let tesseract = OcrBackends::of(&app.state, OcrEngine::Tesseract);
    assert_eq!(tesseract.primary.capabilities().id, "tesseract");
}

/// The interface counts pages from 1 and Rust from 0: "this page" on page 2
/// is index 1.
#[tokio::test]
async fn this_page_puts_words_on_page_two_of_three_only() {
    let app = app().await;
    let (scans, out) = (
        app.write("a.pdf", vec![scan(), scan(), scan()]),
        app.file("out.pdf"),
    );
    app.cache(&scans, &[(0, "one"), (1, "two"), (2, "three")])
        .await;

    let (result, progress) = app.ocr_with_progress(&scans, &out, OcrPages::Page(1)).await;

    let result = result.unwrap();
    assert_eq!(texts(&out), [text(1, "two")]);
    assert_eq!((result.pages_processed, result.skipped_pages), (1, 0));
    assert_eq!(result.page_confidences[0].page_number, 2);
    assert_eq!(progress, [(0, 1), (1, 1)]);
    app.assert_no_work_folder();
}

/// N9: the whole document means each image page. The result counts the rest.
#[tokio::test]
async fn whole_document_reads_the_image_pages_and_counts_the_others() {
    let app = app().await;
    let pages = vec![text_page(), scan(), page(""), scan()];
    let (mixed, out) = (app.write("a.pdf", pages), app.file("out.pdf"));
    app.cache(&mixed, &[(0, "x"), (1, "two"), (2, "x"), (3, "four")])
        .await;

    let result = app.ocr(&mixed, &out, OcrPages::ImagePages).await.unwrap();

    let expected = [text(0, TEXT_OF_TEXT_PAGE), text(1, "two"), text(3, "four")];
    assert_eq!(texts(&out), expected);
    assert_eq!((result.pages_processed, result.skipped_pages), (2, 2));
}

/// N9: a second run skips the pages that are done, and no page gets a second
/// layer.
#[tokio::test]
async fn n9_whole_document_skips_the_page_that_has_a_layer() {
    let app = app().await;
    let scans = app.write("a.pdf", vec![scan(), scan(), scan()]);
    let (first, second, third) = (app.file("1.pdf"), app.file("2.pdf"), app.file("3.pdf"));
    app.cache(&scans, &[(1, "two")]).await;
    app.ocr(&scans, &first, OcrPages::Page(1)).await.unwrap();
    app.cache(&first, &[(0, "one"), (1, "AGAIN"), (2, "three")])
        .await;

    let result = app
        .ocr(&first, &second, OcrPages::ImagePages)
        .await
        .unwrap();

    assert_eq!(
        texts(&second),
        [text(0, "one"), text(1, "two"), text(2, "three")]
    );
    assert_eq!((result.pages_processed, result.skipped_pages), (2, 1));
    let error = app
        .ocr(&second, &third, OcrPages::ImagePages)
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::OcrNoImagePage), "{error:?}");
    assert!(!third.exists());
}

#[tokio::test]
async fn this_page_with_a_layer_says_so_and_writes_no_file() {
    let app = app().await;
    let scans = app.write("a.pdf", vec![scan(), scan()]);
    let (first, second) = (app.file("1.pdf"), app.file("2.pdf"));
    app.cache(&scans, &[(1, "two")]).await;
    app.ocr(&scans, &first, OcrPages::Page(1)).await.unwrap();
    app.cache(&first, &[(1, "AGAIN")]).await;

    let error = app
        .ocr(&first, &second, OcrPages::Page(1))
        .await
        .unwrap_err();

    assert!(
        matches!(error, AppError::OcrLayerExists { page: 2 }),
        "{error:?}"
    );
    assert!(!second.exists());
}

#[tokio::test]
async fn a_document_with_no_image_page_writes_no_file() {
    let app = app().await;
    let (typed, out) = (
        app.write("a.pdf", vec![text_page(), page("")]),
        app.file("out.pdf"),
    );

    let error = app
        .ocr(&typed, &out, OcrPages::ImagePages)
        .await
        .unwrap_err();

    assert!(matches!(error, AppError::OcrNoImagePage), "{error:?}");
    assert!(!out.exists());
    app.assert_no_work_folder();
}

#[tokio::test]
async fn a_page_outside_the_document_is_refused() {
    let app = app().await;
    let (scans, out) = (app.write("a.pdf", vec![scan()]), app.file("out.pdf"));

    let error = app.ocr(&scans, &out, OcrPages::Page(1)).await.unwrap_err();

    assert!(
        matches!(error, AppError::Reason(Reason::PageMissing { page: 2 })),
        "{error:?}"
    );
    assert!(!out.exists());
}

/// N9: Cancel after the last page, before the file is written.
#[tokio::test]
async fn n9_cancel_after_the_last_page_writes_no_file() {
    let app = app().await;
    let (scans, out) = (app.write("a.pdf", vec![scan()]), app.file("out.pdf"));
    app.cache(&scans, &[(0, "one")]).await;
    let registry = app.state.cancellation.clone();

    let outcome = run_ocr(
        &app.state,
        args(&scans, &out, OcrPages::Page(0)),
        move |progress| {
            if progress.done == progress.total {
                registry.cancel("run");
            }
        },
    )
    .await;

    assert!(matches!(outcome, Err(AppError::Cancelled)), "{outcome:?}");
    assert!(!out.exists());
    app.assert_no_work_folder();
}

fn fixture(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    root.join("tests/fixtures/pdfs").join(name)
}

/// The same answer as every other tool (`locked_file_tests`).
#[tokio::test]
async fn a_document_that_needs_its_password_says_so_and_writes_no_file() {
    let app = app().await;
    let (locked, out) = (fixture("password-open.pdf"), app.file("out.pdf"));

    for pages in [OcrPages::ImagePages, OcrPages::Page(0)] {
        let error = app.ocr(&locked, &out, pages).await.unwrap_err();
        assert!(matches!(error, AppError::PasswordRequired), "{error:?}");
    }
    let shown = page_is_image_cmd(locked.display().to_string(), 0).await;
    assert!(
        matches!(shown, Err(AppError::PasswordRequired)),
        "{shown:?}"
    );
    assert!(!out.exists());
}

/// A file that opens with no password and forbids changes: OCR takes it, as
/// Organise and Edit Text do.
#[tokio::test]
async fn a_document_with_permissions_only_is_read_as_by_the_other_tools() {
    let app = app().await;
    let (limited, out) = (fixture("password-permission.pdf"), app.file("out.pdf"));
    app.cache(&limited, &[(0, "one")]).await;
    crate::services::pdf_editor::rotate_pages(&limited, &[(1, 90)], &app.file("turned.pdf"))
        .unwrap();

    app.ocr(&limited, &out, OcrPages::Page(0)).await.unwrap();

    assert_eq!(texts(&out), [text(0, "one")]);
}

/// The scan is an inline image: the page is read, and Edit Text lists it.
#[tokio::test]
async fn a_scan_as_an_inline_image_gets_its_layer() {
    let app = app().await;
    let content = b"q 9 0 0 9 0 0 cm BI /W 1 /H 1 /BPC 8 /CS /G ID \x01 EI Q";
    let (scans, out) = (app.write("a.pdf", vec![page(content)]), app.file("out.pdf"));
    app.cache(&scans, &[(0, "one")]).await;

    app.ocr(&scans, &out, OcrPages::ImagePages).await.unwrap();

    let doc = crate::services::pdf_guard::load_guarded(&out).unwrap();
    assert!(has_ocr_layer(&doc, doc.get_pages()[&1]));
    assert_eq!(texts(&out), [text(0, "one")]);
}

/// The interface sends these forms, and an old request has no `pages`.
#[test]
fn the_page_choice_has_three_forms_on_the_wire() {
    let mut request = serde_json::to_value(options(OcrPages::All)).unwrap();
    let mut read = |pages: Option<serde_json::Value>| {
        request.as_object_mut().unwrap().remove("pages");
        if let Some(pages) = pages {
            request["pages"] = pages;
        }
        serde_json::from_value::<OcrOptions>(request.clone())
            .unwrap()
            .pages
    };

    assert_eq!(read(None), OcrPages::All);
    assert_eq!(read(Some("all".into())), OcrPages::All);
    assert_eq!(read(Some("image_pages".into())), OcrPages::ImagePages);
    assert_eq!(
        read(Some(serde_json::json!({ "page": 1 }))),
        OcrPages::Page(1)
    );
}

// ---- With the real mutool and Tesseract ----

#[tokio::test]
#[cfg_attr(not(feature = "sidecar-tests"), ignore = "needs mutool and Tesseract")]
async fn real_ocr_of_this_page_finds_the_word_on_page_two_only() {
    let app = app().await;
    let (scans, out) = (
        app.write("a.pdf", vec![scan(), scan(), scan()]),
        app.file("out.pdf"),
    );

    app.ocr(&scans, &out, OcrPages::Page(1)).await.unwrap();

    assert_eq!(texts(&out), [text(1, "TEST")]);
    // The second reader: mutool gives the text of the pages in order.
    let read = app.state.mupdf.extract_text(&out).await.unwrap();
    assert_eq!(read.matches("TEST").count(), 1, "{read:?}");
    app.assert_no_work_folder();
}

/// `x0 y0 x1 y1` of the word in the page as a reader shows it, in points from
/// the upper left corner, read by mutool.
async fn shown_box_of_word(app: &App, pdf: &Path) -> [f32; 4] {
    let layout = app.file("layout.xml");
    app.state
        .mupdf
        // 96 is one point for each unit of this format.
        .convert_to_format(
            &DrawnFile::as_it_is(pdf),
            &layout,
            "stext",
            "resolution=96",
            None,
        )
        .await
        .unwrap();
    let xml = std::fs::read_to_string(&layout).unwrap();
    let line = xml.lines().find(|line| line.contains("<line")).expect(&xml);
    let from = line.find("bbox=\"").unwrap() + "bbox=\"".len();
    let numbers = line[from..].split('"').next().unwrap();
    let numbers: Vec<f32> = numbers.split(' ').map(|n| n.parse().unwrap()).collect();
    numbers.try_into().unwrap()
}

/// The word stays in its picture on a turned page and on a page whose crop
/// box does not start at 0. The expected box is that of the picture, in the
/// page as a reader shows it.
#[tokio::test]
#[cfg_attr(not(feature = "sidecar-tests"), ignore = "needs mutool and Tesseract")]
async fn real_words_are_at_their_place_on_turned_and_cropped_pages() {
    let app = app().await;
    let crop = || Object::from(vec![50.into(), 300.into(), 550.into(), 700.into()]);
    // The picture stands on its side in the page and upright on the screen.
    let turned = || page("q 0 104 -52 0 252 150 cm /Im0 Do Q").with("Rotate", 90);
    let cases = [
        ("plain", scan(), [90.0, 348.0, 194.0, 400.0]),
        (
            "cropped",
            scan().with("CropBox", crop()),
            [40.0, 248.0, 144.0, 300.0],
        ),
        ("turned", turned(), [150.0, 200.0, 254.0, 252.0]),
        (
            "turned and cropped",
            turned().with(
                "CropBox",
                vec![100.into(), 50.into(), 500.into(), 750.into()],
            ),
            [100.0, 100.0, 204.0, 152.0],
        ),
    ];
    for (name, page, picture) in cases {
        let input = app.write(&format!("{name}.pdf"), vec![page]);
        let out = app.file(&format!("{name} out.pdf"));
        app.ocr(&input, &out, OcrPages::Page(0)).await.unwrap();

        assert_eq!(texts(&out), [text(0, "TEST")], "{name}");
        let word = shown_box_of_word(&app, &out).await;
        println!("{name}: word {word:?}, picture {picture:?}");
        let inside = word[0] >= picture[0]
            && word[2] <= picture[2]
            && word[1] >= picture[1]
            && word[3] <= picture[3];
        assert!(inside, "{name}: {word:?} outside {picture:?}");
    }
}

/// Reads one word from each page, and fails on one page.
struct FailsOn {
    raster: &'static str,
}

impl OcrBackend for FailsOn {
    fn capabilities(&self) -> OcrBackendCapabilities {
        OcrBackendCapabilities {
            id: "fake",
            display_name: "Fake",
            supported_languages: vec!["eng".into()],
            supports_multi_language: false,
            provides_word_confidence: true,
        }
    }

    fn files_code(&self, _lang: &str) -> AppResult<String> {
        Ok("fake".into())
    }

    fn recognize<'a>(
        &'a self,
        image: &'a Path,
        _lang: &'a str,
        _opts: &'a OcrRecognitionOptions,
    ) -> OcrBackendFuture<'a> {
        let fails = image.ends_with(self.raster);
        Box::pin(async move {
            if fails {
                return Err(AppError::Internal {
                    detail: "the page is broken".into(),
                });
            }
            Ok(vec![word_at("word", [9, 9, 99, 99])])
        })
    }
}

#[tokio::test]
#[cfg_attr(not(feature = "sidecar-tests"), ignore = "needs mutool")]
async fn real_run_with_one_bad_page_of_ten_names_it_and_writes_no_file() {
    let app = app().await;
    let input = app.write("a.pdf", (0..10).map(|_| scan()).collect());
    let (output, rasters) = (app.file("out.pdf"), app.file("rasters"));
    std::fs::create_dir(&rasters).unwrap();
    let files = OcrFiles {
        input,
        output: output.clone(),
        rasters,
    };
    let backends = OcrBackends {
        primary: Arc::new(FailsOn {
            raster: "page-6.png",
        }),
        fallback: None,
        notice: None,
    };

    let outcome = ocr_pdf(
        files,
        options(OcrPages::ImagePages),
        app.state.mupdf.clone(),
        backends,
        app.state.pool.clone(),
        CancellationToken::new(),
        Arc::new(|_| {}),
    )
    .await;

    let error = outcome.unwrap_err();
    assert!(
        matches!(&error, AppError::OcrPageFailed { page: 7, cause } if cause.key() == "internal"),
        "{error:?}"
    );
    assert!(!output.exists());
}

/// The Tesseract processes whose command line names `folder`.
fn tesseract_runs_in(folder: &Path) -> usize {
    let list = "Get-CimInstance Win32_Process -Filter \"Name LIKE 'tesseract%'\" | \
                ForEach-Object { $_.CommandLine }";
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", list])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let folder = folder.file_name().unwrap().to_string_lossy().into_owned();
    let lines = String::from_utf8_lossy(&output.stdout).into_owned();
    lines.lines().filter(|line| line.contains(&folder)).count()
}

/// A page with so many words that Tesseract needs some seconds.
fn full_scan() -> Page {
    let words: String = (0..260)
        .map(|n| {
            format!(
                "q 55 0 0 27 {} {} cm /Im0 Do Q\n",
                20 + n % 10 * 56,
                20 + n / 10 * 29
            )
        })
        .collect();
    page(words)
}

/// Two documents are read at the same time. Cancel ends the process of its
/// run, and the other run finishes. A page that Tesseract finished is in the
/// OCR cache, so an empty cache shows that the process was ended.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[cfg_attr(not(feature = "sidecar-tests"), ignore = "needs mutool and Tesseract")]
async fn real_cancel_ends_the_tesseract_of_its_own_run_only() {
    let (stopped, kept) = (app().await, app().await);
    let progress = Progress::default();
    let start = |app: &App, pages: usize| {
        let input = app.write("a.pdf", (0..pages).map(|_| full_scan()).collect());
        let args = args(&input, &app.file("out.pdf"), OcrPages::ImagePages);
        let (state, sink) = (app.state.clone(), progress.clone());
        let is_kept = app.dir.path() == kept.dir.path();
        tokio::spawn(async move {
            let report = move |now: OcrProgress| {
                if is_kept {
                    sink.lock().unwrap().push((now.done, now.total));
                }
            };
            run_ocr(&state, args, report).await
        })
    };
    let (stopped_run, kept_run) = (start(&stopped, 1), start(&kept, 3));
    let processes = |app: &App| tokio::task::block_in_place(|| tesseract_runs_in(app.dir.path()));
    while processes(&stopped) == 0 || processes(&kept) == 0 {
        assert!(!stopped_run.is_finished() && !kept_run.is_finished());
    }

    stopped.state.cancellation.cancel("run");
    let outcome = stopped_run.await.unwrap();

    assert!(matches!(outcome, Err(AppError::Cancelled)), "{outcome:?}");
    assert_eq!(processes(&stopped), 0);
    assert!(!stopped.has_cached_page(&stopped.file("a.pdf")).await);
    assert!(!stopped.file("out.pdf").exists());
    stopped.assert_no_work_folder();
    let result = kept_run.await.unwrap().unwrap();
    assert_eq!(result.pages_processed, 3);
    assert!(result.characters_recognized > 0);
    // Three pages are read at the same time, and the numbers go up only.
    assert_eq!(*progress.lock().unwrap(), [(0, 3), (1, 3), (2, 3), (3, 3)]);
}

// Part 3: the language files behind a recognition (plan 177 A6, controller
// call 7).

impl App {
    /// The place of a language file that the user added.
    fn language_file(&self, code: &str) -> PathBuf {
        let folder = self.file(EXTRA_DIR);
        folder.join(format!("{code}.traineddata"))
    }

    /// Puts a language file in place, with a time in seconds.
    fn put_language(&self, code: &str, content: &[u8], time: u64) {
        let path = self.language_file(code);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(time);
        file.set_modified(time).unwrap();
    }

    async fn ocr_in(&self, languages: &str, input: &Path, output: &Path) -> AppResult<OcrResult> {
        let mut args = args(input, output, OcrPages::All);
        args.options.language = languages.into();
        run_ocr(&self.state, args, |_| {}).await
    }
}

/// An app whose added languages are in the folder of the test.
async fn app_with_own_languages() -> App {
    let mut app = app().await;
    let setup = bundled_language("eng").parent().unwrap().to_path_buf();
    let languages = OcrLanguageStore::new(setup, Some(app.dir.path().to_path_buf()));
    app.state = app.state.with_ocr_languages(languages);
    app
}

fn bundled_language(code: &str) -> PathBuf {
    let found = OcrLanguageStore::bundled_only().resolve(code).unwrap();
    found[0].path.clone()
}

#[tokio::test]
async fn a_new_language_file_empties_the_page_cache() {
    let app = app_with_own_languages().await;
    let pdf = app.write("a.pdf", vec![scan()]);
    app.put_language("eng", b"first file", 1_000);
    app.cache(&pdf, &[(0, "old")]).await;
    assert!(app.has_cached_page(&pdf).await);

    app.put_language("eng", b"other file", 2_000);
    assert!(!app.has_cached_page(&pdf).await, "another time");
    app.put_language("eng", b"a longer file", 1_000);
    assert!(!app.has_cached_page(&pdf).await, "another size");
    app.put_language("eng", b"first file", 1_000);
    assert!(app.has_cached_page(&pdf).await, "the first file again");
}

#[tokio::test]
async fn a_new_file_of_another_language_keeps_the_page_cache() {
    let app = app_with_own_languages().await;
    let pdf = app.write("a.pdf", vec![scan()]);
    app.cache(&pdf, &[(0, "word")]).await;

    app.put_language("fra", b"french", 1_000);

    assert!(app.has_cached_page(&pdf).await);
}

/// The database of version 1.1.0: its key has the name of the engine only.
#[tokio::test]
async fn a_page_that_an_older_version_read_is_not_used_and_the_app_starts() {
    let app = app().await;
    let pdf = app.write("a.pdf", vec![scan()]);
    let old = OcrCacheKey {
        engine: "tesseract".into(),
        ..app.key(&pdf, 0)
    };
    let page = CachedOcrPage {
        hocr: String::new(),
        pixel_width: 1,
        pixel_height: 1,
    };
    ocr_cache::put(&app.state.pool, &old, &page).await.unwrap();

    db::run_migrations(&app.state.pool).await.unwrap();

    assert!(!app.has_cached_page(&pdf).await);
}

#[tokio::test]
#[cfg_attr(not(feature = "sidecar-tests"), ignore = "needs mutool and Tesseract")]
async fn real_run_after_a_new_language_file_reads_the_page_again() {
    let app = app_with_own_languages().await;
    let (pdf, output) = (app.write("a.pdf", vec![scan()]), app.file("out.pdf"));
    let english = std::fs::read(bundled_language("eng")).unwrap();
    app.put_language("eng", &english, 1_000);

    let mut cache_hits = Vec::new();
    for time in [1_000, 1_000, 2_000] {
        app.put_language("eng", &english, time);
        let result = app.ocr_in("eng", &pdf, &output).await.unwrap();
        cache_hits.push(result.cache_hits);
    }

    assert_eq!(cache_hits, [0, 1, 0]);
}

/// Tesseract reads on with the other languages, so without this check the
/// text would have wrong letters and nobody would know why.
#[tokio::test]
#[cfg_attr(not(feature = "sidecar-tests"), ignore = "needs mutool and Tesseract")]
async fn a_language_that_did_not_load_is_named() {
    let app = app_with_own_languages().await;
    let (pdf, output) = (app.write("a.pdf", vec![scan()]), app.file("out.pdf"));
    let slovak = std::fs::read(bundled_language("slk")).unwrap();
    app.put_language("slk", &slovak[..5_000], 1_000);

    for languages in ["eng+slk", "slk"] {
        let error = app.ocr_in(languages, &pdf, &output).await.unwrap_err();
        let AppError::OcrPageFailed { page: 1, cause } = &error else {
            panic!("{languages}: {error:?}");
        };
        let named = Reason::OcrLanguageDamaged {
            languages: "slk".into(),
        };
        assert!(
            matches!(&**cause, AppError::Reason(reason) if *reason == named),
            "{cause:?}"
        );
        assert!(!output.exists(), "{languages}");
    }
    app.assert_no_work_folder();
}
