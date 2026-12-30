//! Plan 177 A6, controller call 27: a preset of 1.1.0 keeps its pages. The
//! editor test `pageNumbers.test.tsx` reads the same file and proves that the
//! editor sends `sent` for the saved step. The oracle is the code of 1.1.0:
//! the pages count from 1, and "after page" and the page of Crop from 0.
use crate::app_state::AppState;
use crate::commands::pipeline_run::{run_on_files, PipelineRunArgs};
use crate::pipeline::dag::{Pipeline, PipelineNode};
use crate::services::flatten::paper_tests::Paper;
use crate::services::pdf_guard::load_guarded;
use crate::util::progress::ProgressReporter;
use lopdf::Object;
use serde_json::Value;
use std::path::Path;
use tokio_util::sync::CancellationToken;

/// Page 1 is 101 points wide, page 2 is 102 points wide, and so on.
fn five_pages(path: &Path) {
    let mut paper = Paper::new(5);
    for page in 0..5 {
        let width = 101 + page as i64;
        let size = vec![0.into(), 0.into(), width.into(), 200.into()];
        paper.page(page).set("MediaBox", size);
    }
    paper.save(path);
}

/// "2 turned 90" for the second page of the input with a quarter turn.
fn pages_of(path: &Path) -> Vec<String> {
    let doc = load_guarded(path).unwrap();
    let name = |id| {
        let page = doc.get_dictionary(id).unwrap();
        let size = page.get(b"MediaBox").and_then(Object::as_array).unwrap();
        let width = size[2].as_float().unwrap() as i64;
        let mut name = match width {
            101..=105 => (width - 100).to_string(),
            _ => "blank".to_string(),
        };
        if let Ok(turn) = page.get(b"Rotate").and_then(Object::as_i64) {
            name += &format!(" turned {turn}");
        }
        if page.has(b"CropBox") {
            name += " cropped";
        }
        name
    };
    doc.get_pages().into_values().map(name).collect()
}

async fn result_of(step: &Value) -> Vec<Vec<String>> {
    let desk = tempfile::tempdir().unwrap();
    let input = desk.path().join("five.pdf");
    five_pages(&input);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    let state = AppState::new(pool).with_work_root(desk.path().to_path_buf());
    let node = PipelineNode {
        id: "step".into(),
        kind: serde_json::from_value(step.clone()).unwrap(),
    };
    let args = PipelineRunArgs {
        pipeline: Pipeline {
            nodes: vec![node],
            edges: Vec::new(),
        },
        inputs: vec![input.display().to_string()],
        job_id: "pages".into(),
    };
    let (sender, _receiver) = tokio::sync::mpsc::channel(64);
    let reporter = ProgressReporter::new("pages".into(), sender);
    let report = run_on_files(&state, &args, &reporter, CancellationToken::new()).await;
    assert_eq!(report.errors, Vec::new());
    let files = report.output_paths.iter();
    files.map(|path| pages_of(Path::new(path))).collect()
}

#[tokio::test]
async fn a_preset_of_1_1_0_keeps_its_pages() {
    let presets = include_str!("../../../src/pipeline/__tests__/pages-1.1.0.json");
    let presets: Vec<Value> = serde_json::from_str(presets).unwrap();
    assert_eq!(presets.len(), 7);
    for preset in presets {
        let files: Vec<Vec<String>> = serde_json::from_value(preset["files"].clone()).unwrap();
        assert_eq!(
            result_of(&preset["sent"]).await,
            files,
            "{}",
            preset["name"]
        );
    }
}
