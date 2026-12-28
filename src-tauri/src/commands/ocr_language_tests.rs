//! Plan 177 A3, P2: every OCR run uses the languages that
//! `services/ocr_languages.rs` finds, and a run with a missing language stops
//! before its first step.
use super::ocr::{recognize_pdf_pages, usable_fallback, OcrSource, PageCounter};
use crate::app_state::AppState;
use crate::error::AppError;
use crate::pipeline::dag::{
    NodeKind, NodeOcrEngine, NodeOcrOutputMode, Pipeline, PipelineEdge, PipelineNode,
};
use crate::pipeline::executor::run_pipeline;
use crate::pipeline::run_outputs::RunOutputs;
use crate::services::ocr_engine::{OcrBackend, OcrOptions};
use crate::services::ocr_languages::OcrLanguageStore;
use crate::util::progress::{ProgressEvent, ProgressReporter};
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/pdfs/sample.pdf"
);

/// An app whose bundled language folder holds `languages`.
struct App {
    dir: tempfile::TempDir,
    state: AppState,
}

fn app_with(languages: &[&str]) -> App {
    let dir = tempfile::tempdir().unwrap();
    let bundled = dir.path().join("bundled");
    std::fs::create_dir(&bundled).unwrap();
    for code in languages {
        std::fs::write(bundled.join(format!("{code}.traineddata")), "data").unwrap();
    }
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    let state = AppState::new(pool)
        .with_work_root(dir.path().join("work"))
        .with_ocr_languages(OcrLanguageStore::new(
            bundled,
            Some(dir.path().join("data")),
        ));
    App { dir, state }
}

impl App {
    fn tesseract_languages(&self) -> Vec<String> {
        self.state.tesseract.capabilities().supported_languages
    }
}

#[tokio::test]
async fn tesseract_offers_the_languages_of_the_files_only() {
    let app = app_with(&["eng", "pol"]);
    assert_eq!(app.tesseract_languages(), ["eng", "pol"]);

    std::fs::remove_file(app.dir.path().join("bundled/pol.traineddata")).unwrap();

    assert_eq!(app.tesseract_languages(), ["eng"]);
}

#[tokio::test]
async fn ocr_run_names_the_missing_language_before_the_first_page() {
    let app = app_with(&["eng"]);
    let rasters = app.dir.path().join("rasters");
    std::fs::create_dir(&rasters).unwrap();

    let error = recognize_pdf_pages(
        OcrSource {
            pdf: Path::new(SAMPLE),
            rasters: &rasters,
            pages: &[0],
        },
        PageCounter::silent(),
        &OcrOptions {
            language: "eng+fra".into(),
            ..Default::default()
        },
        app.state.mupdf.clone(),
        app.state.tesseract.clone(),
        app.state.pool.clone(),
        CancellationToken::new(),
    )
    .await
    .unwrap_err();

    assert!(
        matches!(&error, AppError::OcrLanguageMissing { detail } if detail == "fra"),
        "{error:?}"
    );
    assert_eq!(std::fs::read_dir(&rasters).unwrap().count(), 0);
}

fn ocr_pipeline(language: &str) -> Pipeline {
    let node = |id: &str, kind| PipelineNode {
        id: id.into(),
        kind,
    };
    let ocr = NodeKind::Ocr {
        engine: NodeOcrEngine::Tesseract,
        language: language.into(),
        dpi: 300,
        output: NodeOcrOutputMode::SearchablePdf,
        deskew: false,
        despeckle: false,
    };
    let open = NodeKind::OpenFile {
        paths: vec![SAMPLE.into()],
    };
    Pipeline {
        nodes: vec![node("open", open), node("ocr", ocr)],
        edges: vec![PipelineEdge {
            from: "open".into(),
            to: "ocr".into(),
        }],
    }
}

async fn run(app: &App, language: &str) -> (Result<Vec<PathBuf>, AppError>, Vec<ProgressEvent>) {
    let (sender, mut events) = tokio::sync::mpsc::channel(32);
    let pipeline = ocr_pipeline(language);
    let result = run_pipeline(
        &app.state,
        &pipeline,
        &[],
        &ProgressReporter::new("ocr-language-test".into(), sender),
        CancellationToken::new(),
        &RunOutputs::new(&pipeline, &[]),
    )
    .await;
    let mut seen = Vec::new();
    while let Ok(event) = events.try_recv() {
        seen.push(event);
    }
    (result, seen)
}

/// A saved pipeline names a language that is gone.
#[tokio::test]
async fn pipeline_with_a_missing_ocr_language_stops_before_its_first_step() {
    let app = app_with(&["eng"]);

    let (result, events) = run(&app, "fra").await;

    let error = result.unwrap_err();
    assert!(
        matches!(&error, AppError::OcrLanguageMissing { detail } if detail == "fra"),
        "{error:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ProgressEvent::Progress { .. })),
        "no step started: {events:?}"
    );
}

#[tokio::test]
async fn pipeline_says_that_no_ocr_language_is_installed() {
    let (result, _) = run(&app_with(&[]), "eng").await;

    assert_eq!(result.unwrap_err().key(), "ocr_no_language");
}

/// RapidOCR failed: Tesseract takes over only with the language of the run.
/// Else the user would read about Tesseract and not about the failure.
#[tokio::test]
async fn fallback_to_tesseract_needs_the_language_of_the_run() {
    let app = app_with(&["eng"]);
    let fallback = || Some(app.state.tesseract.clone() as std::sync::Arc<dyn OcrBackend>);

    assert!(usable_fallback(fallback(), "eng").is_some());
    assert!(usable_fallback(fallback(), "slk").is_none());
    assert!(usable_fallback(None, "eng").is_none());
}

// ---- The callers of Tesseract ----

/// `file: line text` of each live code line under `src` that holds `form`.
/// Skips `*_tests.rs`, comments and all lines after `#[cfg(test)]`.
fn live_lines_with(form: &str) -> Vec<String> {
    fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, files);
            } else {
                files.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&root, &mut files);
    let mut found = Vec::new();
    for path in files {
        let name = path.strip_prefix(&root).unwrap().to_string_lossy();
        if name.ends_with("_tests.rs") || !name.ends_with(".rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let live = source
            .lines()
            .take_while(|line| line.trim() != "#[cfg(test)]")
            .map(str::trim)
            .filter(|line| !line.starts_with("//") && line.contains(form));
        found.extend(live.map(|line| format!("{}: {line}", name.replace('\\', "/"))));
    }
    found.sort();
    found
}

/// One place starts Tesseract, and it takes the folder from the lookup. A new
/// line in one of these lists is a caller that must use the lookup too.
#[test]
fn every_tesseract_run_goes_through_the_one_lookup() {
    assert_eq!(
        live_lines_with("\"tesseract\".into()"),
        ["sidecars/tesseract.rs: name: \"tesseract\".into(),"]
    );
    assert_eq!(
        live_lines_with(".open_for_run("),
        ["sidecars/tesseract.rs: let opening = self.languages.open_for_run(lang);"]
    );
    let folder_arguments = live_lines_with("--tessdata-dir");
    assert_eq!(folder_arguments.len(), 2, "{folder_arguments:?}");
    assert_eq!(
        live_lines_with("folder.dir.display()"),
        ["sidecars/tesseract.rs: folder.dir.display().to_string(),"; 2]
    );
}

/// The names of the language folders are only in the lookup and in the list
/// of the uninstaller.
#[test]
fn only_the_lookup_and_the_uninstaller_name_the_language_folders() {
    assert_eq!(
        live_lines_with("tessdata-"),
        [
            "services/ocr_languages.rs: pub const EXTRA_DIR: &str = \"tessdata-extra\";",
            "services/ocr_languages.rs: pub const MERGED_DIR: &str = \"tessdata-merged\";",
            "sidecars/tesseract.rs: \"--tessdata-dir\".into(),",
            "sidecars/tesseract.rs: \"--tessdata-dir\".into(),",
            "util/uninstall_data.rs: (\"tessdata-extra\", is_ocr_language),",
            "util/uninstall_data.rs: (\"tessdata-merged\", is_ocr_language),",
        ]
    );
    let bundled = live_lines_with("resources/tessdata");
    assert!(
        bundled
            .iter()
            .all(|line| line.starts_with("services/ocr_languages.rs: ")),
        "{bundled:?}"
    );
}
