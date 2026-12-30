// Phase 14 Task 74 — Pipeline executor.
//
// `run_pipeline` topo-sorts the DAG and runs each node in sequence,
// piping outputs from the previous node into the next. Each node calls
// the same service-layer functions / sidecar wrappers as the matching
// standalone tool (Delta U: pipeline node config reuses standalone tool
// surface, and the executor must reuse the same execution surface so the
// behaviour matches bit-for-bit between standalone and pipeline runs).
//
// Cancellation: the caller registers `args.job_id` in the
// `CancellationRegistry`; we poll the token between nodes (a per-node
// long-running sidecar gets the token passed through so it can abort
// mid-call). Progress: emitted between nodes as `(step / total)` ratios.

use crate::app_state::AppState;
use crate::commands::convert_export::{export_file, ExportOptions};
use crate::commands::convert_import::is_picture;
use crate::commands::crop::{crop_file, CropOptions};
use crate::commands::ocr::{check_languages, ocr_file, OcrFiles};
use crate::commands::optimize::{check_ocr_language, OptimizeOptions, OptimizeRun};
use crate::commands::unlock::password_error;
use crate::error::reason::name_of;
use crate::error::Reason;
use crate::error::{on_blocking_thread, run_blocking, AppError, AppResult};
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineNode, PreservationWarning};
use crate::pipeline::output_name::{day_in, OutputName, Variables};
use crate::pipeline::preservation::Artifact;
use crate::pipeline::run_file::RunFile;
use crate::pipeline::run_outputs::RunOutputs;
use crate::pipeline::stamp_step::{StampOptions, StampPictures};
use crate::services::image_to_pdf::{images_to_pdf, ImportPage};
use crate::services::ocr_engine::OcrOptions;
use crate::services::pages::{page_total, refuse_empty, refuse_missing, PageChoice};
use crate::services::pdf_editor;
use crate::services::pdf_guard::refuse_locked;
use crate::services::stamp_pages::stamp_pages;
use crate::services::workspace::inspect_document;
use crate::sidecars::ghostscript::CompressOptions;
use crate::util::cancellation::stop_if_cancelled;
use crate::util::progress::{ProgressReporter, ProgressText};
use crate::util::work_dir::WorkFolder;
use chrono::{Local, Utc};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

/// Delta Y preflight: walk every edge once and emit a warning whenever
/// the downstream node `may_strip` an artifact the upstream node
/// `preserves`. Empty result = clean pipeline. The frontend reads this
/// off `PipelineRunReport.warnings`.
pub fn preflight_warnings(pipeline: &Pipeline) -> Vec<PreservationWarning> {
    // Build id -> kind index so we don't quadratic-search per edge.
    let by_id: HashMap<&str, &NodeKind> = pipeline
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), &n.kind))
        .collect();
    let mut out = Vec::new();
    for edge in &pipeline.edges {
        let (Some(from_kind), Some(to_kind)) =
            (by_id.get(edge.from.as_str()), by_id.get(edge.to.as_str()))
        else {
            continue;
        };
        let from = from_kind.preservation();
        let to = to_kind.preservation();
        let conflict = from.preserves & to.may_strip;
        if !conflict.is_empty() {
            out.push(PreservationWarning {
                from: edge.from.clone(),
                to: edge.to.clone(),
                artifacts: artifact_names(conflict),
            });
        }
    }
    out
}

fn artifact_names(a: Artifact) -> Vec<String> {
    let mut v = Vec::new();
    if a.contains(Artifact::TEXT_LAYER) {
        v.push("text_layer".into());
    }
    if a.contains(Artifact::ANNOTATIONS) {
        v.push("annotations".into());
    }
    if a.contains(Artifact::FORM_FIELDS) {
        v.push("form_fields".into());
    }
    if a.contains(Artifact::BOOKMARKS) {
        v.push("bookmarks".into());
    }
    if a.contains(Artifact::EMBEDDED_FONTS) {
        v.push("embedded_fonts".into());
    }
    if a.contains(Artifact::PDFA_COMPLIANCE) {
        v.push("pdfa_compliance".into());
    }
    if a.contains(Artifact::LINEARIZATION) {
        v.push("linearization".into());
    }
    v
}

/// Run a pipeline over `inputs` and return the final output paths. Each file
/// that the run writes for the user is in `outputs`, also when the run fails.
/// `stamps` has the pictures of the Stamp steps, read before the first file.
///
/// Outputs of node N become inputs of node N+1. If the topology has
/// branches, the linear execution still works because we always consume
/// the full "current_files" list per node; non-linear graphs are out of
/// scope for v1 (the editor UI enforces linear edges).
pub(crate) async fn run_pipeline(
    state: &AppState,
    pipeline: &Pipeline,
    inputs: &[PathBuf],
    reporter: &ProgressReporter,
    cancel: CancellationToken,
    outputs: &RunOutputs,
    stamps: &StampPictures,
) -> AppResult<Vec<PathBuf>> {
    pipeline.validate()?;
    let order = pipeline.topo_order()?;
    check_step_options(state, pipeline)?;
    refuse_locked_inputs(pipeline, &order, inputs, outputs).await?;
    // Plan 177 A1, fix round 2, finding 6: every stage file of the run is in
    // one folder in the app work folder, never in the OS temp folder, so the
    // start cleanup and its retry cover it.
    let folder = state.work_folder("pipeline")?;

    reporter.started(Some(ProgressText::PipelineStarting)).await;

    // Delta Y: log preflight warnings (the run command surfaces them in
    // the report so the frontend can decorate the canvas; we log so the
    // ops logs reflect what the user accepted before running).
    log_preflight_warnings(pipeline);

    let run = NodeRun {
        state,
        pipeline,
        folder: &folder,
        outputs,
        stamps,
        reporter,
        cancel,
    };
    let staged = run.nodes(&order, inputs).await;
    let results = run.results(staged);
    let results = folder.finish_with(results);
    if results.is_ok() {
        let text = Some(ProgressText::PipelineComplete);
        reporter.progress(1.0, text).await;
    }
    results
}

/// Refuses the run before its first step for an OCR language that the engine
/// does not have, for a page with no space for an imported picture, for a step
/// with nothing to do, and for the Watermark step of an old preset, which does
/// not run.
fn check_step_options(state: &AppState, pipeline: &Pipeline) -> AppResult<()> {
    for node in &pipeline.nodes {
        if let Some(reason) = nothing_to_do(&node.kind) {
            return Err(reason.into());
        }
        match &node.kind {
            NodeKind::Ocr {
                engine, language, ..
            } => check_languages(state, *engine, language)?,
            NodeKind::Optimize { options } => check_ocr_language(state, options)?,
            NodeKind::ConvertImport { page, .. } => page.check()?,
            NodeKind::Watermark { .. } => return Err(Reason::PipelineWatermark.into()),
            _ => {}
        }
    }
    Ok(())
}

/// A step that would give its files back as they are, and say that it is done.
/// `useRunStops.ts` says the same before the choice of the files.
fn nothing_to_do(step: &NodeKind) -> Option<Reason> {
    match step {
        NodeKind::Optimize { options } if options.chooses_nothing() => {
            Some(Reason::PipelineOptimizeNone)
        }
        NodeKind::Split { ranges } if ranges.is_empty() => Some(Reason::PipelineSplitNone),
        NodeKind::Extract { pages } if pages.is_empty() => Some(Reason::PipelineExtractNone),
        NodeKind::OrganizeRotate { rotations } if rotations.is_empty() => {
            Some(Reason::PipelineRotateNone)
        }
        NodeKind::OrganizeDelete { pages } if pages.is_empty() => Some(Reason::PipelineDeleteNone),
        NodeKind::OrganizeReorder { new_order } if new_order.is_empty() => {
            Some(Reason::PipelineReorderNone)
        }
        _ => None,
    }
}

/// Refuses the run before its first step when a file needs a password, so a
/// list with one such file writes nothing. A run that starts with Unlock may
/// have one.
async fn refuse_locked_inputs(
    pipeline: &Pipeline,
    order: &[String],
    inputs: &[PathBuf],
    outputs: &RunOutputs,
) -> AppResult<()> {
    let mut files = inputs.to_vec();
    for id in order {
        match &find_node(pipeline, id)?.kind {
            NodeKind::OpenFile { paths } => files = paths.iter().map(PathBuf::from).collect(),
            NodeKind::Unlock { .. } => return Ok(()),
            _ => break,
        }
    }
    for file in files {
        outputs.begin(&file);
        refuse_locked(&file).await?;
    }
    Ok(())
}

/// What every node of one run shares.
struct NodeRun<'a> {
    state: &'a AppState,
    pipeline: &'a Pipeline,
    folder: &'a WorkFolder,
    outputs: &'a RunOutputs,
    stamps: &'a StampPictures,
    reporter: &'a ProgressReporter,
    cancel: CancellationToken,
}

impl NodeRun<'_> {
    /// The end of the run: the saved files take their places together. After a
    /// cancel there is none. After another error the files that are finished
    /// still go to the user, and the error names the file that stopped the run.
    fn results(&self, staged: AppResult<Vec<RunFile>>) -> AppResult<Vec<PathBuf>> {
        if self.cancel.is_cancelled() {
            self.outputs.drop_held();
            return Err(AppError::Cancelled);
        }
        let failed_at = self.outputs.current();
        let saved = self.outputs.place(self.folder, &self.cancel);
        if let Err(error) = &saved {
            tracing::warn!("a result of the run did not get to its folder: {error}");
        }
        match staged {
            Ok(files) => keep_results(self.state, self.folder, self.outputs, &files, &saved?),
            Err(error) => {
                if let Some(file) = failed_at {
                    self.outputs.begin(&file);
                }
                Err(error)
            }
        }
    }

    /// Runs the nodes in `order`; the outputs of one node are the inputs
    /// of the next one.
    async fn nodes(&self, order: &[String], inputs: &[PathBuf]) -> AppResult<Vec<RunFile>> {
        let (state, pipeline, reporter) = (self.state, self.pipeline, self.reporter);
        let cancel = &self.cancel;
        let inputs = inputs.iter().cloned();
        let mut current_files: Vec<RunFile> = inputs.map(RunFile::input).collect();
        let total = order.len().max(1) as f32;
        for (i, node_id) in order.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(AppError::Cancelled);
            }
            let node = find_node(pipeline, node_id)?;
            let label = format!(
                "node {} of {}: {}",
                i + 1,
                order.len(),
                node_label(&node.kind)
            );
            log_node_contract(node, &label);
            let text = ProgressText::PipelineNode {
                step: i as u32 + 1,
                steps: order.len() as u32,
                kind: node_label(&node.kind).into(),
            };
            reporter.progress(i as f32 / total, Some(text)).await;
            let ctx = NodeCtx {
                state,
                inputs: &current_files,
                outputs: self.outputs,
                stamps: self.stamps,
                scratch: self.folder.path(),
                cancel: cancel.clone(),
                node_idx: i,
            };
            current_files = run_node(&node.kind, ctx).await?;
        }
        Ok(current_files)
    }
}

fn log_preflight_warnings(pipeline: &Pipeline) {
    for w in preflight_warnings(pipeline) {
        tracing::warn!(
            from = %w.from,
            to = %w.to,
            artifacts = ?w.artifacts,
            "pipeline preflight: downstream node may strip upstream artifact",
        );
    }
}

fn find_node<'a>(pipeline: &'a Pipeline, node_id: &str) -> AppResult<&'a PipelineNode> {
    pipeline
        .nodes
        .iter()
        .find(|n| n.id == node_id)
        .ok_or_else(|| AppError::Internal {
            detail: format!("node {node_id} disappeared after topo sort"),
        })
}

/// Delta Y: trace each node's preservation contract so a post-run
/// investigation can reconstruct what was guaranteed kept vs what
/// was permitted to be stripped on a per-step basis.
fn log_node_contract(node: &PipelineNode, label: &str) {
    let contract = node.kind.preservation();
    tracing::info!(
        node = %node.id,
        label = %label,
        preserves = ?contract.preserves,
        may_strip = ?contract.may_strip,
        "pipeline node preservation contract",
    );
}

fn node_label(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Compress { .. } => "compress",
        NodeKind::Optimize { .. } => "optimize",
        NodeKind::Unlock { .. } => "unlock",
        NodeKind::Convert { .. } => "convert",
        NodeKind::ConvertImport { .. } => "convert_import",
        NodeKind::Merge {} => "merge",
        NodeKind::Split { .. } => "split",
        NodeKind::Extract { .. } => "extract",
        NodeKind::OrganizeRotate { .. } => "organize_rotate",
        NodeKind::OrganizeDelete { .. } => "organize_delete",
        NodeKind::OrganizeReorder { .. } => "organize_reorder",
        NodeKind::OrganizeInsertBlank { .. } => "organize_insert_blank",
        NodeKind::Crop { .. } => "crop",
        NodeKind::Ocr { .. } => "ocr",
        NodeKind::Stamp { .. } => "stamp",
        NodeKind::Watermark { .. } => "watermark",
        NodeKind::Save { .. } => "save",
        NodeKind::OpenFile { .. } => "open_file",
    }
}

/// The results of a run whose last node is not Save are files of the run's
/// folder, and the caller still reads them after the run. They move into a
/// folder of their own in the app work folder, `pipeline-result-<uuid>`,
/// which stays: the start cleanup removes it when it is older than 24
/// hours. A saved file is already at its place, `saved[number]`, and an input
/// stays where it is. When no other result is there, no folder is made.
fn keep_results(
    state: &AppState,
    folder: &WorkFolder,
    outputs: &RunOutputs,
    files: &[RunFile],
    saved: &[PathBuf],
) -> AppResult<Vec<PathBuf>> {
    let place_of = |file: &RunFile| {
        let place = file.saved().map(|number| saved[number].clone());
        place.unwrap_or_else(|| file.path().to_path_buf())
    };
    let is_staged = |file: &RunFile| place_of(file).starts_with(folder.path());
    if !files.iter().any(is_staged) {
        return Ok(files.iter().map(place_of).collect());
    }
    let results = state.work_folder("pipeline-result")?;
    let kept: AppResult<Vec<PathBuf>> = files
        .iter()
        .map(|file| match is_staged(file) {
            true => move_result(&results, outputs, file),
            false => Ok(place_of(file)),
        })
        .collect();
    if kept.is_err() {
        return results.finish_with(kept);
    }
    results.keep();
    kept
}

/// Moves `file` from the run's folder into `results`, under the name of the
/// input that it comes from.
fn move_result(results: &WorkFolder, outputs: &RunOutputs, file: &RunFile) -> AppResult<PathBuf> {
    let kept = outputs.free_path(results.path(), &OutputName::of(file))?;
    std::fs::rename(file.path(), &kept)?;
    outputs.add(kept.clone());
    Ok(kept)
}

/// Validate the `OpenFile` node's configured paths: each must exist on disk
/// and have a `.pdf` extension (case-insensitive). Pulled out of `run_node`
/// so it is unit-testable without an `AppState`.
pub(crate) fn resolve_open_file_paths(paths: &[String]) -> AppResult<Vec<PathBuf>> {
    if paths.is_empty() {
        return Err(Reason::NoFile.into());
    }

    let mut out = Vec::with_capacity(paths.len());
    for p in paths {
        let path = PathBuf::from(p);
        let is_pdf = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("pdf"))
            .unwrap_or(false);
        if !is_pdf {
            return Err(Reason::NotAPdf {
                file: name_of(&path),
            }
            .into());
        }
        match inspect_document(&path) {
            // `refuse_locked_inputs` let it through: Unlock is the next step.
            Ok(_) | Err(AppError::PasswordRequired) => {}
            Err(error) => return Err(error),
        }
        out.push(path);
    }
    Ok(out)
}

/// Everything one node needs from its surroundings.
struct NodeCtx<'a> {
    state: &'a AppState,
    inputs: &'a [RunFile],
    outputs: &'a RunOutputs,
    stamps: &'a StampPictures,
    /// The folder of the run in the app work folder: every stage file of the
    /// run is under it.
    scratch: &'a Path,
    cancel: CancellationToken,
    node_idx: usize,
}

impl NodeCtx<'_> {
    /// `file` is a result for a folder of the user, under a name that no other
    /// file of the run has. It gets there at the end of the run.
    fn save(&self, file: &RunFile, folder: &Path, name: OutputName) -> AppResult<RunFile> {
        self.begin(file)?;
        Ok(self.outputs.hold(file, folder, name))
    }

    /// A step starts with `file`, unless the user cancelled the run.
    fn begin(&self, file: &RunFile) -> AppResult<()> {
        stop_if_cancelled(&self.cancel)?;
        self.outputs.begin(file.origin());
        Ok(())
    }

    /// Stops the step between two files or parts after a cancel.
    fn step(&self) -> impl Fn(usize) -> anyhow::Result<()> + Send + 'static {
        let cancel = self.cancel.clone();
        move |_| Ok(stop_if_cancelled(&cancel)?)
    }

    /// Asks `check` about the number of pages of each file, before the step
    /// works on the first one.
    async fn check_pages(&self, check: impl Fn(u32) -> Result<(), Reason>) -> AppResult<()> {
        for file in self.inputs {
            self.begin(file)?;
            check(page_total(file.path()).await?)?;
        }
        Ok(())
    }

    /// `<scratch>/<prefix>_<node>_<input>.pdf`
    fn scratch_pdf(&self, prefix: &str, input_idx: usize) -> PathBuf {
        self.scratch
            .join(format!("{prefix}_{}_{input_idx}.pdf", self.node_idx))
    }

    /// `<scratch>/<prefix>_<node>_<input>/`, made here: a folder for a step
    /// that writes more than one file for an input.
    fn scratch_dir(&self, prefix: &str, input_idx: usize) -> AppResult<PathBuf> {
        let name = format!("{prefix}_{}_{input_idx}", self.node_idx);
        let dir = self.scratch.join(name);
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

/// Applies `op(input, output)` on a blocking thread to every input and
/// returns the produced `<prefix>_<node>_<input>.pdf` paths.
async fn map_inputs_blocking<F>(ctx: &NodeCtx<'_>, prefix: &str, op: F) -> AppResult<Vec<RunFile>>
where
    F: Fn(&Path, &Path) -> anyhow::Result<()> + Clone + Send + 'static,
{
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let out = ctx.scratch_pdf(prefix, i);
        let (src_owned, out_owned, op) = (src.path().to_path_buf(), out.clone(), op.clone());
        run_blocking(move || op(&src_owned, &out_owned)).await?;
        outs.push(src.after(out));
    }
    Ok(outs)
}

/// A node's result, boxed so every match arm in `run_node` has one type.
type NodeFuture<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<Vec<RunFile>>> + Send + 'a>>;

async fn run_node(kind: &NodeKind, ctx: NodeCtx<'_>) -> AppResult<Vec<RunFile>> {
    let running: NodeFuture<'_> = match kind {
        NodeKind::Compress { options } => Box::pin(run_compress_node(&ctx, *options)),
        NodeKind::Optimize { options } => Box::pin(run_optimize_node(&ctx, options)),
        NodeKind::Unlock { password } => Box::pin(run_unlock_node(&ctx, password.as_deref())),
        NodeKind::Convert { options, out_dir } => {
            Box::pin(run_convert_node(&ctx, options, out_dir.as_deref()))
        }
        NodeKind::ConvertImport { extra_inputs, page } => {
            Box::pin(run_convert_import_node(&ctx, extra_inputs, *page))
        }
        NodeKind::Merge {} => Box::pin(run_merge_node(&ctx)),
        NodeKind::Split { ranges } => Box::pin(run_split_node(&ctx, ranges)),
        NodeKind::Extract { pages } => Box::pin(run_extract_node(&ctx, pages)),
        NodeKind::OrganizeRotate { rotations } => Box::pin(run_rotate_node(&ctx, rotations)),
        NodeKind::OrganizeDelete { pages } => Box::pin(run_delete_node(&ctx, pages)),
        NodeKind::OrganizeReorder { new_order } => Box::pin(run_reorder_node(&ctx, new_order)),
        NodeKind::OrganizeInsertBlank {
            after_page_index,
            width,
            height,
        } => Box::pin(run_insert_blank_node(
            &ctx,
            *after_page_index,
            *width,
            *height,
        )),
        NodeKind::Crop { options } => Box::pin(run_crop_node(&ctx, options)),
        NodeKind::Ocr {
            engine,
            language,
            dpi,
            output,
        } => {
            let options = OcrOptions {
                engine: *engine,
                language: language.clone(),
                dpi: *dpi,
                output: *output,
                ..OcrOptions::default()
            };
            Box::pin(run_ocr_node(&ctx, options))
        }
        NodeKind::Stamp { options } => Box::pin(run_stamp_node(&ctx, options)),
        // `check_step_options` stops such a run before its first step.
        NodeKind::Watermark { .. } => {
            Box::pin(std::future::ready(Err(Reason::PipelineWatermark.into())))
        }
        NodeKind::OpenFile { paths } => {
            // This node is an explicit source. Configured paths replace
            // ambient command inputs instead of being appended to them.
            let opened = resolve_open_file_paths(paths);
            let opened = opened.map(|paths| paths.into_iter().map(RunFile::input).collect());
            Box::pin(std::future::ready(opened))
        }
        NodeKind::Save { dir, name_template } => {
            Box::pin(std::future::ready(run_save_node(&ctx, dir, name_template)))
        }
    };
    running.await
}

async fn run_extract_node(ctx: &NodeCtx<'_>, pages: &[u32]) -> AppResult<Vec<RunFile>> {
    let pages = pages.to_vec();
    let choice = PageChoice::List(pages.clone());
    ctx.check_pages(|total| choice.of(total).map(drop)).await?;
    map_inputs_blocking(ctx, "extract", move |src, out| {
        pdf_editor::extract_pages(src, &pages, out)
    })
    .await
}

async fn run_rotate_node(ctx: &NodeCtx<'_>, rotations: &[[i64; 2]]) -> AppResult<Vec<RunFile>> {
    // A number that is no page number becomes 0, which no document has.
    let page = |page: i64| u32::try_from(page).unwrap_or(0);
    let pairs: Vec<(u32, i64)> = rotations.iter().map(|[p, d]| (page(*p), *d)).collect();
    let asked = || pairs.iter().map(|(page, _)| *page);
    ctx.check_pages(|total| refuse_missing(asked(), total))
        .await?;
    map_inputs_blocking(ctx, "rotate", move |src, out| {
        pdf_editor::rotate_pages(src, &pairs, out)
    })
    .await
}

async fn run_delete_node(ctx: &NodeCtx<'_>, pages: &[u32]) -> AppResult<Vec<RunFile>> {
    let pages = pages.to_vec();
    ctx.check_pages(|total| refuse_missing(pages.iter().copied(), total))
        .await?;
    map_inputs_blocking(ctx, "delete", move |src, out| {
        pdf_editor::delete_pages(src, &pages, out)
    })
    .await
}

async fn run_reorder_node(ctx: &NodeCtx<'_>, new_order: &[u32]) -> AppResult<Vec<RunFile>> {
    let order = new_order.to_vec();
    ctx.check_pages(|total| {
        refuse_empty(&order)?;
        refuse_missing(order.iter().copied(), total)
    })
    .await?;
    map_inputs_blocking(ctx, "reorder", move |src, out| {
        pdf_editor::reorder_pages(src, &order, out)
    })
    .await
}

async fn run_insert_blank_node(
    ctx: &NodeCtx<'_>,
    after: u32,
    w: f32,
    h: f32,
) -> AppResult<Vec<RunFile>> {
    map_inputs_blocking(ctx, "insertblank", move |src, out| {
        pdf_editor::insert_blank_page(src, after, out, w, h)
    })
    .await
}

async fn run_compress_node(ctx: &NodeCtx<'_>, options: CompressOptions) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let dst = ctx.scratch_pdf("compress", i);
        let gs = &ctx.state.gs;
        gs.compress(src.path(), &dst, options, Some(ctx.cancel.clone()))
            .await?;
        outs.push(src.after(dst));
    }
    Ok(outs)
}

async fn run_optimize_node(
    ctx: &NodeCtx<'_>,
    options: &OptimizeOptions,
) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let run = OptimizeRun {
            state: ctx.state,
            options,
            scratch: &ctx.scratch_dir("optimize", i)?,
            cancel: ctx.cancel.clone(),
            report: Arc::new(|_| {}),
        };
        outs.push(src.after(run.stages(src.path()).await?.file));
    }
    Ok(outs)
}

async fn run_unlock_node(ctx: &NodeCtx<'_>, password: Option<&str>) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let dst = ctx.scratch_pdf("unlock", i);
        let (qpdf, cancel) = (&ctx.state.qpdf, Some(ctx.cancel.clone()));
        let unlocked = qpdf.decrypt(src.path(), &dst, password, cancel).await;
        unlocked.map_err(|error| password_error(error, password))?;
        outs.push(src.after(dst));
    }
    Ok(outs)
}

/// Converts each file. Most formats do not feed a later step; the files then
/// go to a Save step or into the list of results. A chosen `out_dir` gets them
/// as a Save step does (`NodeCtx::save`).
async fn run_convert_node(
    ctx: &NodeCtx<'_>,
    options: &ExportOptions,
    out_dir: Option<&str>,
) -> AppResult<Vec<RunFile>> {
    ctx.check_pages(|total| options.pages.of(total).map(drop))
        .await?;
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let dir = ctx.scratch_dir("convert", i)?;
        outs.extend(export_file(ctx.state, src, options, &dir, &ctx.cancel).await?);
    }
    match out_dir {
        Some(out_dir) => copy_into(ctx, &outs, out_dir),
        None => Ok(outs),
    }
}

/// Each of `files` is a result for `dir`, under the name of its input.
fn copy_into(ctx: &NodeCtx<'_>, files: &[RunFile], dir: &str) -> AppResult<Vec<RunFile>> {
    let folder = output_folder(dir)?;
    let save = |file| ctx.save(file, folder, OutputName::of(file));
    files.iter().map(save).collect()
}

/// The folder of the user that a step writes into. It is made when it is not
/// there. A path with no drive would land in the folder of the program.
fn output_folder(dir: &str) -> AppResult<&Path> {
    let folder = Path::new(dir);
    let refused = || AppError::OutputFolder { path: dir.into() };
    if !folder.is_absolute() {
        return Err(refused());
    }
    std::fs::create_dir_all(folder)
        .map_err(|error| AppError::io_cause(&error).unwrap_or_else(refused))?;
    Ok(folder)
}

async fn run_convert_import_node(
    ctx: &NodeCtx<'_>,
    extra_inputs: &[String],
    page: ImportPage,
) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    let extra = extra_inputs.iter().map(PathBuf::from).map(RunFile::input);
    let combined = ctx.inputs.iter().cloned().chain(extra);
    for (idx, src) in combined.enumerate() {
        ctx.begin(&src)?;
        // LibreOffice names its file after the input, and two inputs can have
        // one name, so each one has a folder of its own.
        let dir = ctx.scratch_dir("import", idx)?;
        let made = if is_picture(src.path()) {
            let (picture, out) = (vec![src.path().to_path_buf()], dir.join("picture.pdf"));
            run_blocking(move || images_to_pdf(&picture, &out, &page, |_| Ok(())).map(|()| out))
                .await?
        } else {
            let soffice = &ctx.state.soffice;
            soffice
                .convert_to_pdf(src.path(), &dir, Some(ctx.cancel.clone()))
                .await?
        };
        outs.push(src.after(made));
    }
    Ok(outs)
}

async fn run_merge_node(ctx: &NodeCtx<'_>) -> AppResult<Vec<RunFile>> {
    let Some(first) = ctx.inputs.first() else {
        return Ok(vec![]);
    };
    let dst = ctx.scratch.join(format!("merged_{}.pdf", ctx.node_idx));
    let inputs = ctx.inputs.iter().map(|file| file.path().to_path_buf());
    let inputs_owned: Vec<PathBuf> = inputs.collect();
    let dst_owned = dst.clone();
    let step = ctx.step();
    run_blocking(move || pdf_editor::merge_pdfs(&inputs_owned, &dst_owned, step)).await?;
    Ok(vec![first.after(dst)])
}

async fn run_split_node(ctx: &NodeCtx<'_>, ranges: &[[u32; 2]]) -> AppResult<Vec<RunFile>> {
    let ranges = pdf_editor::split_ranges(ranges);
    ctx.check_pages(|total| pdf_editor::check_ranges(&ranges, total))
        .await?;
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let dir = ctx.scratch_dir("split", i)?;
        let r = ranges.clone();
        let src_owned = src.path().to_path_buf();
        let dir_owned = dir.clone();
        let step = ctx.step();
        let parts =
            run_blocking(move || pdf_editor::split_pdf(&src_owned, &r, &dir_owned, step)).await?;
        let parts = parts.into_iter().zip(1..);
        outs.extend(parts.map(|(path, number)| src.part(number, path)));
    }
    Ok(outs)
}

async fn run_crop_node(ctx: &NodeCtx<'_>, options: &CropOptions) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let out = ctx.scratch_pdf("crop", i);
        let dir = ctx.scratch_dir("crop", i)?;
        let token = ctx.cancel.clone();
        crop_file(ctx.state, src.path(), &out, options, &dir, token).await?;
        outs.push(src.after(out));
    }
    Ok(outs)
}

/// Draws the stamp as the Stamp and watermark panel does (`stamp_pages`). Two
/// Stamp steps give two stamps.
async fn run_stamp_node(ctx: &NodeCtx<'_>, options: &StampOptions) -> AppResult<Vec<RunFile>> {
    let picture = ctx.stamps.picture(&options.stamp)?;
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let out = ctx.scratch_pdf("stamp", i);
        let pages = options.pages.of(page_total(src.path()).await?);
        let (input, output) = (src.path().to_path_buf(), out.clone());
        let (picture, place, opacity) = (picture.to_path_buf(), options.place(), options.opacity);
        on_blocking_thread(move || {
            stamp_pages(&input, &output, &picture, &place, pages.as_deref(), opacity)
        })
        .await?;
        outs.push(src.after(out));
    }
    Ok(outs)
}

async fn run_ocr_node(ctx: &NodeCtx<'_>, options: OcrOptions) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (idx, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let files = OcrFiles {
            input: src.path().to_path_buf(),
            output: ctx.scratch_pdf("ocr", idx),
            rasters: ctx.scratch_dir("ocr", idx)?,
        };
        let silent = std::sync::Arc::new(|_| ());
        let made = ocr_file(
            ctx.state,
            files,
            options.clone(),
            ctx.cancel.clone(),
            silent,
        );
        let made = made.await.map_err(without_page)?;
        let paths = made.output_paths.into_iter().map(PathBuf::from);
        outs.extend(paths.map(|path| src.after(path)));
    }
    Ok(outs)
}

/// A step says which file failed and why; the page is a word of the OCR run
/// of one document.
fn without_page(error: AppError) -> AppError {
    match error {
        AppError::OcrPageFailed { cause, .. } => *cause,
        other => other,
    }
}

fn run_save_node(ctx: &NodeCtx<'_>, dir: &str, name_template: &str) -> AppResult<Vec<RunFile>> {
    let folder = output_folder(dir)?;
    let date = day_in(&Local, Utc::now());
    let files = ctx.inputs.iter().enumerate();
    files
        .map(|(index, file)| {
            let date = &date;
            let name = OutputName::from_template(name_template, &Variables { file, index, date });
            ctx.save(file, folder, name)
        })
        .collect()
}

#[cfg(test)]
mod open_file_tests {
    use super::{resolve_open_file_paths, run_pipeline};
    use crate::app_state::AppState;
    use crate::pipeline::dag::{NodeKind, Pipeline, PipelineNode};
    use crate::pipeline::run_outputs::RunOutputs;
    use crate::util::progress::ProgressReporter;
    use sqlx::sqlite::SqlitePoolOptions;
    use tokio::sync::mpsc;
    use tokio_util::sync::CancellationToken;

    fn open_file_pipeline(paths: Vec<String>) -> Pipeline {
        Pipeline {
            nodes: vec![PipelineNode {
                id: "open".into(),
                kind: NodeKind::OpenFile { paths },
            }],
            edges: Vec::new(),
        }
    }

    /// An `AppState` with `work` as its work folder (a unit test never
    /// uses the work folder of the installed app).
    fn test_state(work: &tempfile::TempDir) -> AppState {
        let pool = SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        AppState::new(pool).with_work_root(work.path().to_path_buf())
    }

    fn test_reporter() -> ProgressReporter {
        let (tx, _rx) = mpsc::channel(8);
        ProgressReporter::new("open-file-test".into(), tx)
    }

    #[test]
    fn resolves_existing_pdf() {
        let pdf =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pdfs/sample.pdf");
        let out = resolve_open_file_paths(&[pdf.display().to_string()]).unwrap();
        assert_eq!(out, vec![pdf]);
    }

    #[test]
    fn missing_file_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("missing.pdf");
        let err = resolve_open_file_paths(&[missing.display().to_string()])
            .expect_err("missing file must error");
        assert_eq!(err.key(), "file_not_found");
    }

    #[test]
    fn non_pdf_extension_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let txt = tmp.path().join("a.txt");
        std::fs::File::create(&txt).unwrap();
        let err = resolve_open_file_paths(&[txt.display().to_string()])
            .expect_err("non-pdf extension must error");
        assert_eq!(err.key(), "not_a_pdf");
    }

    #[test]
    fn empty_selection_errors() {
        let err = resolve_open_file_paths(&[]).expect_err("empty selection must error");
        assert_eq!(err.key(), "no_file");
    }

    #[tokio::test]
    async fn executor_uses_open_file_node_as_source() {
        let pdf =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pdfs/sample.pdf");
        let pipeline = open_file_pipeline(vec![pdf.display().to_string()]);
        let work = tempfile::tempdir().unwrap();

        let out = run_pipeline(
            &test_state(&work),
            &pipeline,
            &[],
            &test_reporter(),
            CancellationToken::new(),
            &RunOutputs::new(&pipeline, &[]),
            &Default::default(),
        )
        .await
        .unwrap();

        assert_eq!(out, vec![pdf]);
    }

    /// The progress of a run is a code with its values, never an English
    /// sentence: the screen writes it in the chosen language.
    #[tokio::test]
    async fn progress_of_a_run_is_a_code_with_values() {
        let pdf =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pdfs/sample.pdf");
        let pipeline = open_file_pipeline(vec![pdf.display().to_string()]);
        let work = tempfile::tempdir().unwrap();
        let (tx, mut rx) = mpsc::channel(8);
        let reporter = ProgressReporter::new("codes".into(), tx);

        run_pipeline(
            &test_state(&work),
            &pipeline,
            &[],
            &reporter,
            CancellationToken::new(),
            &RunOutputs::new(&pipeline, &[]),
            &Default::default(),
        )
        .await
        .unwrap();
        drop(reporter);

        let mut sent = Vec::new();
        while let Some(event) = rx.recv().await {
            sent.push(serde_json::to_value(&event).unwrap()["label"].clone());
        }
        assert_eq!(
            sent,
            vec![
                serde_json::json!({ "code": "pipeline_starting" }),
                serde_json::json!({
                    "code": "pipeline_node", "step": 1, "steps": 1, "kind": "open_file"
                }),
                serde_json::json!({ "code": "pipeline_complete" }),
            ]
        );
    }

    #[tokio::test]
    async fn executor_reports_missing_open_file() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("missing.pdf");
        let pipeline = open_file_pipeline(vec![missing.display().to_string()]);
        let work = tempfile::tempdir().unwrap();

        let err = run_pipeline(
            &test_state(&work),
            &pipeline,
            &[],
            &test_reporter(),
            CancellationToken::new(),
            &RunOutputs::new(&pipeline, &[]),
            &Default::default(),
        )
        .await
        .expect_err("missing open-file source must fail");

        assert_eq!(err.key(), "file_not_found");
    }
}

// Delta W: page_dimensions + ensure_helv_font now live in commands::ocr.rs
// (inject_text_layers shares them with the pipeline OCR node).
