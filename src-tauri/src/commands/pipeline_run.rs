// Phase 14 Task 77 — Pipeline run commands.
//
// Two entry points:
//
//   * `pipeline_run_cmd`         — run a pipeline over an explicit list
//                                  of input PDFs (e.g. "Run on files").
//   * `pipeline_run_on_folder_cmd` — walk a directory (depth ≤ 2) for
//                                    *.pdf and run the pipeline over each
//                                    file independently. Per-file errors
//                                    do not abort the run.
//
// Both register a CancellationToken under `args.job_id`, emit
// ProgressReporter events on the global event channel, and return a
// `PipelineRunReport` carrying output paths, per-file errors, and the
// Delta Y preflight warnings the editor renders inline.
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::pipeline::dag::{NodeError, Pipeline, PipelineRunReport};
use crate::pipeline::executor::{preflight_warnings, run_pipeline};
use crate::pipeline::run_outputs::RunOutputs;
use crate::util::job_progress::JobProgress;
use crate::util::progress::{ProgressEvent, ProgressReporter, ProgressText};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::ipc::Channel;
use tauri::State;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Specta-friendly progress event for the pipeline channel: `ratio` and a
/// `label` code for progress, a `message` code for Done, and
/// `{key, detail}` for errors.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum PipelineProgressEvent {
    Started {
        job_id: String,
        label: Option<ProgressText>,
    },
    Progress {
        job_id: String,
        ratio: f32,
        label: Option<ProgressText>,
    },
    Done {
        job_id: String,
        message: Option<ProgressText>,
    },
    Error {
        job_id: String,
        key: String,
        detail: Option<String>,
    },
}

impl PipelineProgressEvent {
    fn from_internal(ev: ProgressEvent) -> Self {
        match ev {
            ProgressEvent::Started { job_id, label } => Self::Started { job_id, label },
            ProgressEvent::Progress {
                job_id,
                ratio,
                label,
            } => Self::Progress {
                job_id,
                ratio,
                label,
            },
            ProgressEvent::Done { job_id, message } => Self::Done { job_id, message },
            ProgressEvent::Error {
                job_id,
                key,
                detail,
            } => Self::Error {
                job_id,
                key,
                detail,
            },
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, specta::Type)]
pub struct PipelineRunArgs {
    pub pipeline: Pipeline,
    pub inputs: Vec<String>,
    pub job_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, specta::Type)]
pub struct PipelineRunFolderArgs {
    pub pipeline: Pipeline,
    pub folder: String,
    pub job_id: String,
}

/// Pump the internal mpsc::Receiver into the Tauri Channel. The channel
/// is created per-call by the frontend; events go through the typed
/// `PipelineProgressEvent` so the bindings generator can produce a
/// matching union without falling into the serde_json::Value recursion. The
/// share also goes to the job list, as for every other tool.
async fn pump(
    mut rx: mpsc::Receiver<ProgressEvent>,
    out: Channel<PipelineProgressEvent>,
    job: JobProgress,
) {
    while let Some(ev) = rx.recv().await {
        if let ProgressEvent::Progress { ratio, .. } = &ev {
            job.ratio(*ratio);
        }
        let _ = out.send(PipelineProgressEvent::from_internal(ev));
    }
}

#[tauri::command]
#[specta::specta]
pub async fn pipeline_run_cmd(
    state: State<'_, AppState>,
    args: PipelineRunArgs,
    on_event: Channel<PipelineProgressEvent>,
) -> AppResult<PipelineRunReport> {
    // Register a cancellation token under this job id so the frontend
    // (or the user) can call cancel_job(job_id) to stop the run mid-way.
    let token = state.cancellation.register(&args.job_id);

    let (tx, rx) = mpsc::channel(64);
    let reporter = ProgressReporter::new(args.job_id.clone(), tx);
    let job = state.job_started(&args.job_id);
    let pump_handle = tokio::spawn(pump(rx, on_event, job));

    let report = run_on_files(&state, &args, &reporter, token).await;

    state.cancellation.forget(&args.job_id);
    // Drain remaining events before returning so the channel doesn't
    // close mid-send.
    drop(reporter);
    let _ = pump_handle.await;
    Ok(report)
}

/// The body of `pipeline_run_cmd`: one run over `args.inputs`.
///
/// Plan 177 A1, fix round 2, finding 3: a failed run gives one report row
/// and one error event. Each has the key of the error and its detail as two
/// fields, so the front end translates the cause.
pub(crate) async fn run_on_files(
    state: &AppState,
    args: &PipelineRunArgs,
    reporter: &ProgressReporter,
    token: CancellationToken,
) -> PipelineRunReport {
    let mut report = PipelineRunReport {
        warnings: preflight_warnings(&args.pipeline),
        ..PipelineRunReport::default()
    };
    let inputs: Vec<PathBuf> = args.inputs.iter().map(PathBuf::from).collect();
    let outputs = RunOutputs::new(&args.pipeline, &inputs);
    let pipeline = &args.pipeline;
    let outcome = run_pipeline(state, pipeline, &inputs, reporter, token, &outputs).await;
    report.files_written = outputs.count_on_disk() as u32;

    match outcome {
        Ok(outs) => {
            report.success = 1;
            report.output_paths = outs.into_iter().map(|p| p.display().to_string()).collect();
            let count = report.files_written;
            reporter
                .done(Some(ProgressText::OutputsWritten { count }))
                .await;
        }
        Err(e) => {
            report.failed = 1;
            report.errors = failed_rows(&args.inputs, outputs.current(), &e);
            reporter.error(e.key().to_string(), e.detail()).await;
        }
    }
    report
}

/// The row of the file that stopped the run, and a row for each other input: a
/// run over a list is one run, so none of them is done.
fn failed_rows(inputs: &[String], failed: Option<PathBuf>, error: &AppError) -> Vec<NodeError> {
    let first = || inputs.first().cloned().unwrap_or_default();
    let failed = failed.map_or_else(first, |file| file.display().to_string());
    let others = inputs.iter().filter(|input| **input != failed);
    let stopped = others.map(|input| NodeError::of(input.clone(), &AppError::RunStopped));
    let mut rows = vec![NodeError::of(failed.clone(), error)];
    rows.extend(stopped);
    rows
}

#[tauri::command]
#[specta::specta]
pub async fn pipeline_run_on_folder_cmd(
    state: State<'_, AppState>,
    args: PipelineRunFolderArgs,
    on_event: Channel<PipelineProgressEvent>,
) -> AppResult<PipelineRunReport> {
    let folder = std::path::Path::new(&args.folder);
    if !folder.exists() {
        return Err(AppError::FileNotFound {
            path: args.folder.clone(),
        });
    }
    let inputs = folder_pdf_inputs(folder);

    let token = state.cancellation.register(&args.job_id);
    let (tx, rx) = mpsc::channel(256);
    let reporter = ProgressReporter::new(args.job_id.clone(), tx);
    let job = state.job_started(&args.job_id);
    let pump_handle = tokio::spawn(pump(rx, on_event, job));

    let report = run_on_each(&state, &args.pipeline, &inputs, &reporter, token).await;

    state.cancellation.forget(&args.job_id);
    drop(reporter);
    let _ = pump_handle.await;
    Ok(report)
}

/// The body of `pipeline_run_on_folder_cmd`: one run for each file of
/// `inputs`. A file that fails gives one report row with the key of its
/// error and the detail as two fields; the other files still run.
pub(crate) async fn run_on_each(
    state: &AppState,
    pipeline: &Pipeline,
    inputs: &[PathBuf],
    reporter: &ProgressReporter,
    token: CancellationToken,
) -> PipelineRunReport {
    let mut report = PipelineRunReport {
        warnings: preflight_warnings(pipeline),
        ..PipelineRunReport::default()
    };
    if inputs.is_empty() {
        reporter.done(Some(ProgressText::NoPdfFiles)).await;
        return report;
    }

    let count = inputs.len() as u32;
    reporter
        .started(Some(ProgressText::ProcessingFiles { count }))
        .await;

    // One for all files, so the results of two files never share a path.
    let outputs = RunOutputs::new(pipeline, inputs);
    for (idx, input) in inputs.iter().enumerate() {
        if token.is_cancelled() {
            report.errors.push(NodeError::of(
                input.display().to_string(),
                &AppError::Cancelled,
            ));
            report.failed += 1;
            continue;
        }
        // The steps of one file fill the piece of the bar of that file.
        let part = reporter.part(idx, inputs.len());
        let name = input.file_name().unwrap_or_default().to_string_lossy();
        let text = ProgressText::File {
            step: idx as u32 + 1,
            steps: count,
            name: name.into_owned(),
        };
        part.progress(0.0, Some(text)).await;
        let one = std::slice::from_ref(input);
        match run_pipeline(state, pipeline, one, &part, token.clone(), &outputs).await {
            Ok(outs) => {
                report.success += 1;
                report
                    .output_paths
                    .extend(outs.into_iter().map(|p| p.display().to_string()));
            }
            Err(e) => {
                report.failed += 1;
                report
                    .errors
                    .push(NodeError::of(input.display().to_string(), &e));
            }
        }
    }

    report.files_written = outputs.count_on_disk() as u32;
    reporter
        .done(Some(ProgressText::Finished {
            succeeded: report.success as u32,
            failed: report.failed as u32,
        }))
        .await;
    report
}

fn folder_pdf_inputs(folder: &std::path::Path) -> Vec<PathBuf> {
    let mut inputs: Vec<PathBuf> = Vec::new();
    for entry in walkdir::WalkDir::new(folder)
        .max_depth(2)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file()
            && entry
                .path()
                .extension()
                .and_then(|x| x.to_str())
                .map(|s| s.eq_ignore_ascii_case("pdf"))
                .unwrap_or(false)
        {
            inputs.push(entry.path().to_path_buf());
        }
    }
    inputs
}
