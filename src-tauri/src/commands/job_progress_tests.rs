//! Plan 177 A6, controller call 9: "Rust sends `job:progress` where a true
//! share is known: pages of a rendered or recognised document, files of a
//! batch, steps of the Pipeline. Ghostscript and LibreOffice give none. No
//! invented numbers."
//!
//! Oracle: the number of real things in each input. The tests run the bodies
//! of the commands and keep every event that goes to the front end.
use crate::app_state::AppState;
use crate::commands::compare::compare_visual;
use crate::commands::compress::compress_pdf;
use crate::commands::convert_export::convert_pdf_export;
use crate::commands::convert_import::convert_to_pdf;
use crate::commands::crop::{crop_pdf, CropOptions};
use crate::commands::extract::extract;
use crate::commands::locked_file_tests::export_options;
use crate::commands::merge::merge;
use crate::commands::ocr::run_ocr;
use crate::commands::optimize::{optimize_pdf, OptimizeOptions};
use crate::commands::pipeline_run::run_on_each;
use crate::commands::split::split_into_files;
use crate::commands::unlock::unlock_pdf;
use crate::error::AppResult;
use crate::pipeline::dag::Pipeline;
use crate::services::flatten::paper_tests::Paper;
use crate::sidecars::ghostscript::CompressOptions;
use crate::util::job_progress::JobProgressEvent;
use crate::util::progress::{ProgressEvent, ProgressReporter};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

/// The moment at which the user cancels the job "job".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Moment {
    /// The job list hears of the job.
    Start,
    /// The first file or part is done.
    Middle,
    /// Each result is complete, and none is at its place.
    End,
}

pub(super) struct Desk {
    pub files: TempDir,
    pub state: AppState,
    events: Arc<Mutex<Vec<JobProgressEvent>>>,
    cancel_at: Arc<Mutex<Option<Moment>>>,
}

impl Desk {
    pub async fn new() -> Self {
        let files = tempfile::tempdir().unwrap();
        std::fs::create_dir(files.path().join("work")).unwrap();
        let database = files.path().join("cache.db");
        let pool = crate::persistence::db::create_pool(&database)
            .await
            .unwrap();
        crate::persistence::db::run_migrations(&pool).await.unwrap();
        let events: Arc<Mutex<Vec<JobProgressEvent>>> = Arc::default();
        let sink = events.clone();
        let cancel_at: Arc<Mutex<Option<Moment>>> = Arc::default();
        let mut state = AppState::new(pool).with_work_root(files.path().join("work"));
        let (jobs, when) = (state.cancellation.clone(), cancel_at.clone());
        let at = Arc::new(move |moment| {
            if *when.lock().unwrap() == Some(moment) {
                jobs.cancel("job");
            }
        });
        let user = at.clone();
        state.before_last_look = Some(Arc::new(move || user(Moment::End)));
        let state = state.with_job_events(Arc::new(move |event| {
            at(match event {
                JobProgressEvent::Started { .. } => Moment::Start,
                JobProgressEvent::Progress { .. } => Moment::Middle,
            });
            sink.lock().unwrap().push(event);
        }));
        Self {
            files,
            state,
            events,
            cancel_at,
        }
    }

    /// The user cancels each later run at `moment`.
    pub fn cancel_at(&self, moment: Option<Moment>) {
        *self.cancel_at.lock().unwrap() = moment;
    }

    pub fn at(&self, name: &str) -> String {
        self.files.path().join(name).display().to_string()
    }

    pub fn paper(&self, name: &str, pages: usize) -> String {
        Paper::new(pages).save(&self.files.path().join(name));
        self.at(name)
    }

    /// The shares of the job "job", after its one start.
    pub fn shares(&self) -> Vec<f32> {
        let events = std::mem::take(&mut *self.events.lock().unwrap());
        let start = JobProgressEvent::Started {
            job_id: "job".into(),
        };
        assert_eq!(events.first(), Some(&start));
        let shares = events.into_iter().skip(1).map(|event| match event {
            JobProgressEvent::Progress { job_id, ratio } if job_id == "job" => ratio,
            other => panic!("{other:?}"),
        });
        shares.collect()
    }

    /// The arguments of a tool page that reads "in.pdf" and writes "out.pdf".
    fn one(&self, extra: Value) -> Value {
        let (input, output) = (self.at("in.pdf"), self.at("out.pdf"));
        let mut args = json!({ "input": input, "output": output, "job_id": "job" });
        let more = extra.as_object().unwrap().clone();
        args.as_object_mut().unwrap().extend(more);
        args
    }

    /// Runs one tool page for a PDF with five pages.
    pub async fn run(&self, tool: &str) -> AppResult<()> {
        self.paper("in.pdf", 5);
        match tool {
            "merge" | "split" | "pictures to PDF" | "compare" => self.run_counted(tool).await,
            _ => self.run_whole(tool).await,
        }
    }

    /// A tool page that counts its files, parts or pages.
    async fn run_counted(&self, tool: &str) -> AppResult<()> {
        let (state, input) = (&self.state, self.at("in.pdf"));
        match tool {
            "merge" => {
                let args = self.one(json!({ "inputs": [input, input, input, input] }));
                merge(state, read(args)).await.map(drop)
            }
            "split" => {
                let parts = json!([[1, 1], [2, 2], [3, 3], [4, 5]]);
                let args = json!({ "input": input, "ranges": parts, "out_dir": self.at("out"), "job_id": "job" });
                split_into_files(state, read(args)).await.map(drop)
            }
            "pictures to PDF" => {
                let picture = self.at("in.png");
                image::RgbaImage::new(4, 4).save(&picture).unwrap();
                let page = crate::services::image_to_pdf::ImportPage::default();
                let inputs = [&picture; 4];
                let args = self.one(json!({ "inputs": inputs, "page": page }));
                convert_to_pdf(state, read(args)).await.map(drop)
            }
            "compare" => {
                let args = json!({ "left": input, "right": input, "job_id": "job", "dpi": 36, "tolerance": 0.1 });
                compare_visual(state, read(args)).await.map(drop)
            }
            _ => panic!("{tool}"),
        }
    }

    /// A tool page that waits for one step or one program.
    async fn run_whole(&self, tool: &str) -> AppResult<()> {
        let (state, input) = (&self.state, self.at("in.pdf"));
        let one = |extra: Value| self.one(extra);
        let export = |format: &str| json!({ "input": input, "options": export_options(format), "out_dir": self.at("out"), "job_id": "job" });
        match tool {
            "extract" => extract(state, read(one(json!({ "pages": [1, 2] }))))
                .await
                .map(drop),
            "compress" => compress_pdf(
                state,
                read(one(json!({ "options": CompressOptions::default() }))),
            )
            .await
            .map(drop),
            "optimize" => {
                let options = OptimizeOptions {
                    linearize: true,
                    remove_unused: true,
                    object_streams: true,
                    remove_metadata: crate::services::metadata::MetadataField::ALL.to_vec(),
                    ..OptimizeOptions::default()
                };
                let args = one(json!({ "options": options }));
                optimize_pdf(state, read(args)).await.map(drop)
            }
            "unlock" => unlock_pdf(state, read(one(json!({ "password": null }))))
                .await
                .map(drop),
            "export to pictures" => convert_pdf_export(state, read(export("png")))
                .await
                .map(drop),
            "export to text" => convert_pdf_export(state, read(export("txt")))
                .await
                .map(drop),
            "crop" => {
                let options = CropOptions::to([10.0, 10.0, 100.0, 100.0]);
                crop_pdf(state, read(one(json!({ "options": options }))))
                    .await
                    .map(drop)
            }
            "ocr" => {
                let options =
                    json!({ "language": "eng", "dpi": 72, "psm": 3, "output": "pdf_plus_text" });
                run_ocr(state, read(one(json!({ "options": options }))), |_| ())
                    .await
                    .map(drop)
            }
            _ => panic!("{tool}"),
        }
    }
}

pub(super) fn read<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

/// Input: each tool page for a PDF with five pages, four files or four parts.
/// Expected: a share after each counted thing but the last one, and no share
/// for a tool that waits for one external program.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real sidecars; --features sidecar-tests"
)]
async fn progress_has_no_invented_share() {
    const NONE: &[f32] = &[];
    let quarters: &[f32] = &[0.25, 0.5, 0.75];
    let desk = Desk::new().await;
    for (tool, expected) in [
        ("merge", quarters),
        ("split", quarters),
        ("pictures to PDF", quarters),
        ("compare", &[0.2, 0.4, 0.6, 0.8]),
        ("extract", NONE),
        ("compress", NONE),
        ("optimize", NONE),
        ("unlock", NONE),
        ("export to pictures", NONE),
        ("export to text", NONE),
    ] {
        desk.run(tool).await.unwrap();
        assert_eq!(desk.shares(), expected, "{tool}");
    }
}

/// The pages that OCR reads, from its cache here. The last one gives no share:
/// the result is not at its place yet.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real Tesseract; --features sidecar-tests"
)]
async fn ocr_counts_its_pages() {
    let desk = Desk::new().await;
    let input = desk.paper("in.pdf", 3);
    let args = json!({
        "input": input, "output": desk.at("out.pdf"), "job_id": "job",
        "options": {
            "language": "eng", "dpi": 72, "psm": 3, "output": "searchable_pdf",
        },
    });

    run_ocr(&desk.state, read(args), |_| ()).await.unwrap();

    assert_eq!(desk.shares(), [0.33, 0.66]);
}

/// 250 parts: one message for each whole percent, not one for each part.
#[tokio::test]
async fn a_long_job_sends_one_message_for_each_percent() {
    let desk = Desk::new().await;
    let input = desk.paper("in.pdf", 1);
    let parts = vec![[1, 1]; 250];
    let args =
        json!({ "input": input, "ranges": parts, "out_dir": desk.at("out"), "job_id": "job" });

    split_into_files(&desk.state, read(args)).await.unwrap();

    let expected: Vec<f32> = (1..100).map(|percent| percent as f32 / 100.0).collect();
    assert_eq!(desk.shares(), expected);
}

/// A run over a folder is one run for the user. Input: three files, two steps.
/// Expected: the shares of six steps, each one time or more, and 1 only at the
/// end.
#[tokio::test]
async fn the_share_of_a_folder_run_only_grows() {
    let desk = Desk::new().await;
    let inputs = ["a.pdf", "b.pdf", "c.pdf"].map(|name| PathBuf::from(desk.paper(name, 1)));
    let pipeline: Pipeline = read(json!({
        "nodes": [
            { "id": "turn", "kind": { "type": "organize_rotate", "rotations": [[1, 90]] } },
            { "id": "save", "kind": { "type": "save", "dir": desk.at("out"), "name_template": "{stem}" } },
        ],
        "edges": [{ "from": "turn", "to": "save" }],
    }));
    let (sender, mut receiver) = tokio::sync::mpsc::channel(64);
    let reporter = ProgressReporter::new("job".into(), sender);

    run_on_each(
        &desk.state,
        &pipeline,
        &inputs,
        &reporter,
        CancellationToken::new(),
    )
    .await;
    drop(reporter);

    let (mut starts, mut shares) = (0, Vec::new());
    while let Some(event) = receiver.recv().await {
        match event {
            ProgressEvent::Started { .. } => starts += 1,
            ProgressEvent::Progress { ratio, .. } => shares.push((ratio * 6.0).round() as u32),
            _ => {}
        }
    }
    assert_eq!(starts, 1);
    assert!(shares.is_sorted(), "{shares:?}");
    let whole_runs = shares.iter().filter(|share| **share == 6).count();
    assert_eq!((shares.first(), whole_runs), (Some(&0), 1), "{shares:?}");
    shares.dedup();
    assert_eq!(shares, [0, 1, 2, 3, 4, 5, 6]);
}
