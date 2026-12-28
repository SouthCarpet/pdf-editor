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
use crate::commands::flatten::flatten_for_tool;
use crate::commands::ocr::{
    recognize_pdf_pages, usable_fallback, OcrSource, PageCounter, RecognizedOcrPage,
};
use crate::commands::unlock::password_error;
use crate::error::{run_blocking, AppError, AppResult};
use crate::pipeline::dag::{
    NodeExportFormat, NodeKind, NodeOcrOutputMode, Pipeline, PipelineNode, PreservationWarning,
};
use crate::pipeline::output_name::{OutputName, Variables};
use crate::pipeline::preservation::Artifact;
use crate::pipeline::run_file::RunFile;
use crate::pipeline::run_outputs::RunOutputs;
use crate::services::drawn_file::DrawnFile;
use crate::services::ocr_engine::{OcrBackend, OcrEngine, OcrOptions, OcrOutputMode, OcrPages};
use crate::services::pdf_editor;
use crate::services::pdf_guard::refuse_locked;
use crate::services::workspace::inspect_document;
use crate::util::progress::{ProgressReporter, ProgressText};
use crate::util::work_dir::WorkFolder;
use chrono::Utc;
use std::collections::HashMap;
use std::ops::RangeInclusive;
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
) -> AppResult<Vec<PathBuf>> {
    pipeline.validate().map_err(|e| AppError::InvalidArgument {
        detail: e.to_string(),
    })?;
    let order = pipeline.topo_order().map_err(|e| AppError::Internal {
        detail: e.to_string(),
    })?;
    check_ocr_languages(state, pipeline)?;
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
        reporter,
        cancel,
    };
    let staged = run.nodes(&order, inputs).await;
    let results = staged.and_then(|files| keep_results(state, &folder, outputs, files));
    let results = folder.finish_with(results);
    if results.is_ok() {
        let text = Some(ProgressText::PipelineComplete);
        reporter.progress(1.0, text).await;
    }
    results
}

/// Refuses the run before its first step when an OCR step names a language
/// that its engine does not have.
fn check_ocr_languages(state: &AppState, pipeline: &Pipeline) -> AppResult<()> {
    for node in &pipeline.nodes {
        if let NodeKind::Ocr {
            engine, language, ..
        } = &node.kind
        {
            let (backend, _) = ocr_node_backends(state, ocr_engine(engine));
            backend.check_languages(language)?;
        }
    }
    Ok(())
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
    reporter: &'a ProgressReporter,
    cancel: CancellationToken,
}

impl NodeRun<'_> {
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
            current_files = run_node(
                state,
                &node.kind,
                &current_files,
                self.folder,
                self.outputs,
                cancel.clone(),
                i,
            )
            .await?;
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
        NodeKind::Watermark { .. } => "watermark",
        NodeKind::Save { .. } => "save",
        NodeKind::OpenFile { .. } => "open_file",
    }
}

/// The results of a run whose last node is not Save are files of the run's
/// folder, and the caller still reads them after the run. They move into a
/// folder of their own in the app work folder, `pipeline-result-<uuid>`,
/// which stays: the start cleanup removes it when it is older than 24
/// hours. A result outside the run's folder (a saved file, an input) stays
/// where it is. When no result is in the run's folder, no folder is made.
fn keep_results(
    state: &AppState,
    folder: &WorkFolder,
    outputs: &RunOutputs,
    files: Vec<RunFile>,
) -> AppResult<Vec<PathBuf>> {
    let is_staged = |file: &RunFile| file.path().starts_with(folder.path());
    if !files.iter().any(is_staged) {
        return Ok(files.iter().map(|file| file.path().to_path_buf()).collect());
    }
    let results = state.work_folder("pipeline-result")?;
    let kept: AppResult<Vec<PathBuf>> = files
        .iter()
        .map(|file| match is_staged(file) {
            true => move_result(&results, outputs, file),
            false => Ok(file.path().to_path_buf()),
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
        return Err(AppError::InvalidArgument {
            detail: "open_file: no file selected".into(),
        });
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
            return Err(AppError::InvalidArgument {
                detail: format!("open_file: {p} is not a .pdf file"),
            });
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
    /// The folder of the run in the app work folder.
    folder: &'a WorkFolder,
    outputs: &'a RunOutputs,
    /// The path of `folder`: every stage file of the run is under it.
    scratch: &'a Path,
    cancel: CancellationToken,
    node_idx: usize,
}

impl NodeCtx<'_> {
    /// Puts `src` at the user path `dst` with an atomic replace. A file of
    /// the run's folder is read through the pin of that folder, so a link
    /// in its place is refused and never followed.
    fn put(&self, src: &Path, dst: &Path) -> AppResult<()> {
        if src.starts_with(self.scratch) {
            return self.folder.commit(src, dst);
        }
        crate::util::atomic_write::copy_replace(src, dst).map_err(AppError::from)
    }

    /// Puts `file` into a folder of the user, under a name that no other file
    /// of the run has.
    fn save(&self, file: &RunFile, folder: &Path, name: &OutputName) -> AppResult<RunFile> {
        self.begin(file)?;
        let target = self.outputs.free_path(folder, name)?;
        self.put(file.path(), &target)?;
        self.outputs.add(target.clone());
        Ok(file.after(target))
    }

    /// A step starts with `file`, unless the user cancelled the run.
    fn begin(&self, file: &RunFile) -> AppResult<()> {
        if self.cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        self.outputs.begin(file.origin());
        Ok(())
    }

    /// `<scratch>/<prefix>_<node>_<input>.pdf`
    fn scratch_pdf(&self, prefix: &str, input_idx: usize) -> PathBuf {
        self.scratch
            .join(format!("{prefix}_{}_{input_idx}.pdf", self.node_idx))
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

async fn run_node(
    state: &AppState,
    kind: &NodeKind,
    inputs: &[RunFile],
    folder: &WorkFolder,
    outputs: &RunOutputs,
    cancel: CancellationToken,
    node_idx: usize,
) -> AppResult<Vec<RunFile>> {
    let ctx = NodeCtx {
        state,
        inputs,
        folder,
        outputs,
        scratch: folder.path(),
        cancel,
        node_idx,
    };
    let running: NodeFuture<'_> = match kind {
        NodeKind::Compress {
            preset,
            custom_quality: _,
            custom_dpi: _,
            // Delta U extension fields — survive over FFI; advisory until
            // GhostscriptWrapper grows knobs for them.
            color_dpi: _,
            gray_dpi: _,
            mono_dpi: _,
            color_mode: _,
            filter: _,
            downsample: _,
            remove_exif: _,
        } => Box::pin(run_compress_node(&ctx, (*preset).into())),
        NodeKind::Optimize {
            linearize,
            remove_unused,
            subset_fonts,
            subset_min_percent: _,
            object_streams,
            object_streams_level: _,
            strip_metadata,
            strip_metadata_fields: _,
            flatten_annotations,
            flatten_include_forms,
            remove_form_data,
            make_searchable_ocr,
            ocr_dpi: _,
            convert_pdfa,
            pdfa_engine: _,
        } => {
            let stages = OptimizeStages {
                flatten_annotations: *flatten_annotations,
                flatten_include_forms: *flatten_include_forms,
                subset_fonts: *subset_fonts,
                object_streams: *object_streams,
                remove_unused: *remove_unused,
                linearize: *linearize,
                make_searchable_ocr: make_searchable_ocr.is_some(),
                convert_pdfa: *convert_pdfa,
                strip_metadata: *strip_metadata,
                remove_form_data: *remove_form_data,
            };
            Box::pin(run_optimize_node(&ctx, stages))
        }
        NodeKind::Unlock { password } => Box::pin(run_unlock_node(&ctx, password.as_deref())),
        NodeKind::Convert {
            format,
            out_dir,
            raster_dpi: _,
            raster_color_mode: _,
            jpeg_quality: _,
            tiff_compression: _,
            page_range: _,
            txt_encoding: _,
            txt_layout: _,
            txt_page_separator: _,
            html_single_file: _,
            html_embed_images_base64: _,
            office_preserve_formatting: _,
            office_embed_images: _,
            office_page_break: _,
            pdfa_version: _,
            pdfa_engine: _,
            pdfa_embed_all_fonts: _,
        } => Box::pin(run_convert_node(&ctx, format, out_dir.as_deref())),
        NodeKind::ConvertImport {
            extra_inputs,
            page_size: _,
            custom_width_mm: _,
            custom_height_mm: _,
            orientation: _,
            margins: _,
            custom_margin_mm: _,
            image_fit: _,
            arrangement: _,
        } => Box::pin(run_convert_import_node(&ctx, extra_inputs)),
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
        NodeKind::Crop {
            bbox,
            auto_detect,
            apply_to_all_pages,
            page_index,
            aspect_ratio: _,
            aspect_ratio_w: _,
            aspect_ratio_h: _,
            page_size_preset: _,
            margin_preset: _,
            margin_custom_mm: _,
            apply_to: _,
            apply_range: _,
            auto_detect_threshold,
        } => {
            let spec = CropSpec {
                bbox: *bbox,
                auto_detect: *auto_detect,
                apply_to_all_pages: *apply_to_all_pages,
                page_index: *page_index,
                auto_threshold: *auto_detect_threshold,
            };
            Box::pin(run_crop_node(&ctx, spec))
        }
        NodeKind::Ocr {
            engine,
            language,
            dpi,
            output,
            deskew,
            despeckle,
        } => {
            let opts = ocr_node_options(engine, language, *dpi, output, *deskew, *despeckle);
            Box::pin(run_ocr_node(&ctx, opts))
        }
        NodeKind::Watermark { text, opacity } => {
            Box::pin(std::future::ready(watermark_unimplemented(text, *opacity)))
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

fn watermark_unimplemented(text: &str, opacity: f32) -> AppResult<Vec<RunFile>> {
    // Per non-negotiable rule #1 (no hardcoded fonts in PDF output)
    // and rule #2 (no silent fallback to Standard 14): the Watermark
    // node intentionally surfaces `Unimplemented` until the
    // Watermark tool's font picker (list_fonts_cmd + FontSubsetter)
    // is wired. The standalone Watermark tool does not ship in
    // Phase 14; ship the executor with a clean error sentinel rather
    // than a Helvetica-substitution surprise.
    tracing::warn!(
        "watermark node ({} chars, opacity={}) — Unimplemented until font picker lands",
        text.len(),
        opacity
    );
    Err(AppError::Unimplemented {
        feature: "pipeline.watermark (awaits Watermark tool font picker)".into(),
    })
}

async fn run_extract_node(ctx: &NodeCtx<'_>, pages: &[u32]) -> AppResult<Vec<RunFile>> {
    let pages = pages.to_vec();
    map_inputs_blocking(ctx, "extract", move |src, out| {
        pdf_editor::extract_pages(src, &pages, out)
    })
    .await
}

async fn run_rotate_node(ctx: &NodeCtx<'_>, rotations: &[[i64; 2]]) -> AppResult<Vec<RunFile>> {
    let pairs: Vec<(u32, i64)> = rotations.iter().map(|[p, d]| (*p as u32, *d)).collect();
    map_inputs_blocking(ctx, "rotate", move |src, out| {
        pdf_editor::rotate_pages(src, &pairs, out)
    })
    .await
}

async fn run_delete_node(ctx: &NodeCtx<'_>, pages: &[u32]) -> AppResult<Vec<RunFile>> {
    let pages = pages.to_vec();
    map_inputs_blocking(ctx, "delete", move |src, out| {
        pdf_editor::delete_pages(src, &pages, out)
    })
    .await
}

async fn run_reorder_node(ctx: &NodeCtx<'_>, new_order: &[u32]) -> AppResult<Vec<RunFile>> {
    let order = new_order.to_vec();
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

async fn run_compress_node(
    ctx: &NodeCtx<'_>,
    preset: crate::sidecars::ghostscript::CompressionPreset,
) -> AppResult<Vec<RunFile>> {
    // Custom quality/dpi are advisory; GhostscriptWrapper::compress
    // doesn't yet take custom knobs (Phase 9 ships preset-only). The
    // pipeline accepts the fields so the UI form survives across the
    // FFI boundary, and a follow-up phase can wire them through.
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let dst = ctx.scratch_pdf("compress", i);
        ctx.state
            .gs
            .compress(src.path(), &dst, preset, Some(ctx.cancel.clone()))
            .await?;
        outs.push(src.after(dst));
    }
    Ok(outs)
}

/// The Optimize node's switches that the pipeline acts on.
struct OptimizeStages {
    flatten_annotations: bool,
    flatten_include_forms: bool,
    subset_fonts: bool,
    object_streams: bool,
    remove_unused: bool,
    linearize: bool,
    make_searchable_ocr: bool,
    convert_pdfa: Option<u8>,
    strip_metadata: bool,
    remove_form_data: bool,
}

async fn run_optimize_node(ctx: &NodeCtx<'_>, stages: OptimizeStages) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let current = optimize_core_stages(ctx, &stages, src.path(), i).await?;
        let last = optimize_finish_stages(ctx, &stages, current, i).await?;
        outs.push(src.after(last));
    }
    Ok(outs)
}

async fn optimize_core_stages(
    ctx: &NodeCtx<'_>,
    stages: &OptimizeStages,
    src: &Path,
    i: usize,
) -> AppResult<PathBuf> {
    let state = ctx.state;
    let mut current = src.to_path_buf();
    if stages.flatten_annotations {
        let next = ctx.scratch_pdf("opt_flatten", i);
        let with_fields = stages.flatten_include_forms;
        flatten_for_tool(state, &current, &next, with_fields, ctx.cancel.clone()).await?;
        current = next;
    }
    if stages.subset_fonts {
        let next = ctx.scratch_pdf("opt_subset", i);
        state
            .mupdf
            .clean_subset_fonts(&current, &next, Some(ctx.cancel.clone()))
            .await?;
        current = next;
    }
    if stages.object_streams || stages.remove_unused {
        let next = ctx.scratch_pdf("opt_os", i);
        state
            .qpdf
            .object_streams_generate(&current, &next, Some(ctx.cancel.clone()))
            .await?;
        current = next;
    }
    if stages.linearize {
        let next = ctx.scratch_pdf("opt_lin", i);
        state
            .qpdf
            .linearize(&current, &next, Some(ctx.cancel.clone()))
            .await?;
        current = next;
    }
    Ok(current)
}

async fn optimize_finish_stages(
    ctx: &NodeCtx<'_>,
    stages: &OptimizeStages,
    mut current: PathBuf,
    i: usize,
) -> AppResult<PathBuf> {
    if stages.make_searchable_ocr {
        warn_ocr_ignored();
    }
    if let Some(version) = stages.convert_pdfa {
        current = optimize_pdfa_stage(ctx, &current, version, i).await?;
    }
    if stages.strip_metadata || stages.remove_form_data {
        current = optimize_strip_stage(ctx, &current, stages, i).await?;
    }
    Ok(current)
}

fn warn_ocr_ignored() {
    // Optimize-stage OCR — Phase 13 wired the full OCR
    // command but Optimize currently elides it (see
    // commands/optimize.rs). Pipeline follows the same
    // policy: log + skip. The user can chain a dedicated
    // OCR node before/after Optimize for the real layer.
    tracing::warn!("pipeline optimize: make_searchable_ocr ignored (use an OCR node instead)");
}

async fn optimize_pdfa_stage(
    ctx: &NodeCtx<'_>,
    current: &Path,
    version: u8,
    i: usize,
) -> AppResult<PathBuf> {
    let lo_target =
        "pdf:writer_pdf_Export:{\"SelectPdfVersion\":{\"type\":\"long\",\"value\":\"2\"}}";
    let lo_attempt = through_office(ctx, current, lo_target, "pdf", i).await;
    match lo_attempt {
        Ok(out) => Ok(out),
        Err(_) => {
            let gs_out = ctx.scratch_pdf("opt_pdfa", i);
            ctx.state
                .gs
                .convert_to_pdfa(current, &gs_out, version, Some(ctx.cancel.clone()))
                .await?;
            Ok(gs_out)
        }
    }
}

async fn optimize_strip_stage(
    ctx: &NodeCtx<'_>,
    current: &Path,
    stages: &OptimizeStages,
    i: usize,
) -> AppResult<PathBuf> {
    let cur = current.to_path_buf();
    let next = ctx.scratch_pdf("opt_strip", i);
    let next_cloned = next.clone();
    let strip = stages.strip_metadata;
    let removeform = stages.remove_form_data;
    tokio::task::spawn_blocking(move || strip_pdf_entries(&cur, &next_cloned, strip, removeform))
        .await
        .map_err(AppError::join)??;
    Ok(next)
}

fn strip_pdf_entries(cur: &Path, out: &Path, strip: bool, removeform: bool) -> AppResult<()> {
    let mut doc = crate::services::pdf_guard::load_guarded(cur).map_err(AppError::pdf_load)?;
    if strip {
        doc.trailer.remove(b"Info");
        remove_catalog_entry(&mut doc, b"Metadata");
    }
    if removeform {
        remove_catalog_entry(&mut doc, b"AcroForm");
    }
    doc.compress();
    doc.save(out).map_err(AppError::from)?;
    Ok(())
}

fn remove_catalog_entry(doc: &mut lopdf::Document, key: &[u8]) {
    if let Ok(catalog_id) = doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
        if let Some(catalog) = doc.objects.get_mut(&catalog_id) {
            if let Ok(d) = catalog.as_dict_mut() {
                d.remove(key);
            }
        }
    }
}

async fn run_unlock_node(ctx: &NodeCtx<'_>, password: Option<&str>) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let dst = ctx.scratch_pdf("unlock", i);
        let unlocked = ctx.state.qpdf.decrypt(src.path(), &dst, password).await;
        unlocked.map_err(|error| password_error(error, password))?;
        outs.push(src.after(dst));
    }
    Ok(outs)
}

async fn run_convert_node(
    ctx: &NodeCtx<'_>,
    format: &NodeExportFormat,
    out_dir: Option<&str>,
) -> AppResult<Vec<RunFile>> {
    // Convert produces non-PDF outputs (PNG/JPG/TIFF/TXT/DOCX/...);
    // those don't feed back into a downstream PDF pipeline. We
    // still return them so the caller can collect them in a Save
    // node OR show them in the result list.
    // Plan 177 A1 fix round 1: the tools always write into the run's
    // folder; a chosen `out_dir` gets each finished file through an atomic
    // replace (`NodeCtx::save`).
    let mut outs = Vec::new();
    for (idx, src) in ctx.inputs.iter().enumerate() {
        outs.extend(convert_one(ctx, format, src, idx).await?);
    }
    match out_dir {
        Some(out_dir) => copy_into(ctx, &outs, out_dir),
        None => Ok(outs),
    }
}

/// Puts each of `files` into `dir` under the name of its input, each one with
/// an atomic replace.
fn copy_into(ctx: &NodeCtx<'_>, files: &[RunFile], dir: &str) -> AppResult<Vec<RunFile>> {
    let folder = output_folder(dir)?;
    let save = |file| ctx.save(file, folder, &OutputName::of(file));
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

async fn convert_one(
    ctx: &NodeCtx<'_>,
    format: &NodeExportFormat,
    src: &RunFile,
    idx: usize,
) -> AppResult<Vec<RunFile>> {
    ctx.begin(src)?;
    let input = src.path();
    let made = match format {
        NodeExportFormat::Png => return convert_to_pictures(ctx, src, idx, "png", "png").await,
        NodeExportFormat::Jpg => return convert_to_pictures(ctx, src, idx, "jpeg", "jpg").await,
        NodeExportFormat::Tiff => through_mutool(ctx, input, "tiff", "tiff", idx).await,
        NodeExportFormat::Html => through_mutool(ctx, input, "html", "html", idx).await,
        NodeExportFormat::Txt => convert_to_text(ctx, input, idx).await,
        NodeExportFormat::Docx => through_office(ctx, input, "docx", "docx", idx).await,
        NodeExportFormat::Odt => through_office(ctx, input, "odt", "odt", idx).await,
        NodeExportFormat::Rtf => through_office(ctx, input, "rtf", "rtf", idx).await,
        NodeExportFormat::Epub => through_office(ctx, input, "epub", "epub", idx).await,
        NodeExportFormat::Pdfa => convert_pdfa(ctx, input, idx).await,
    };
    Ok(vec![src.after(made?)])
}

async fn convert_to_text(ctx: &NodeCtx<'_>, src: &Path, idx: usize) -> AppResult<PathBuf> {
    let out = converted(ctx, idx, "txt");
    let text = ctx.state.mupdf.extract_text(src).await?;
    tokio::fs::write(&out, text).await.map_err(AppError::from)?;
    Ok(out)
}

/// The stage file of input `idx` of a Convert step.
fn converted(ctx: &NodeCtx<'_>, idx: usize, end: &str) -> PathBuf {
    ctx.scratch
        .join(format!("convert_{}_{idx}.{end}", ctx.node_idx))
}

async fn through_mutool(
    ctx: &NodeCtx<'_>,
    src: &Path,
    format: &str,
    ext: &str,
    idx: usize,
) -> AppResult<PathBuf> {
    let out = converted(ctx, idx, ext);
    let drawn = DrawnFile::of(src, ctx.scratch).await?;
    ctx.state
        .mupdf
        .convert_to_format(&drawn, &out, format, 150, Some(ctx.cancel.clone()))
        .await?;
    Ok(out)
}

/// One picture for each page.
async fn convert_to_pictures(
    ctx: &NodeCtx<'_>,
    src: &RunFile,
    idx: usize,
    format: &str,
    ext: &str,
) -> AppResult<Vec<RunFile>> {
    through_mutool(ctx, src.path(), format, &format!("%d.{ext}"), idx).await?;
    let pictures = (1..).map(|page| (page, converted(ctx, idx, &format!("{page}.{ext}"))));
    let made = pictures.take_while(|(_, picture)| picture.exists());
    Ok(made
        .map(|(page, picture)| src.page(page, picture))
        .collect())
}

/// Converts `src` with LibreOffice. The program names its file after the
/// input, and two inputs can have one name, so each file moves to a name of
/// its own before the next one comes.
async fn through_office(
    ctx: &NodeCtx<'_>,
    src: &Path,
    target: &str,
    ext: &str,
    idx: usize,
) -> AppResult<PathBuf> {
    let dir = ctx.scratch.join(format!("office_{}", ctx.node_idx));
    std::fs::create_dir_all(&dir)?;
    let made = ctx
        .state
        .soffice
        .convert(src, &dir, target, Some(ctx.cancel.clone()))
        .await?;
    let own = ctx
        .scratch
        .join(format!("office_{}_{idx}.{ext}", ctx.node_idx));
    std::fs::rename(&made, &own)?;
    Ok(own)
}

async fn convert_pdfa(ctx: &NodeCtx<'_>, src: &Path, idx: usize) -> AppResult<PathBuf> {
    // Delta E: LO primary, GS fallback.
    let lo_target =
        "pdf:writer_pdf_Export:{\"SelectPdfVersion\":{\"type\":\"long\",\"value\":\"2\"}}";
    match through_office(ctx, src, lo_target, "pdf", idx).await {
        Ok(out) => Ok(out),
        Err(_) => {
            let gs_out = converted(ctx, idx, "pdf");
            ctx.state
                .gs
                .convert_to_pdfa(src, &gs_out, 2, Some(ctx.cancel.clone()))
                .await?;
            Ok(gs_out)
        }
    }
}

async fn run_convert_import_node(
    ctx: &NodeCtx<'_>,
    extra_inputs: &[String],
) -> AppResult<Vec<RunFile>> {
    // Convert non-PDF inputs to PDFs via LibreOffice. Image-to-PDF
    // for bitmaps would be ideal but the existing pipeline routes
    // both office and image inputs through soffice in
    // commands::convert_import (image_to_pdf is the alternative
    // service); we mirror the simpler soffice path for v1 across
    // both image and office types.
    let mut outs = Vec::new();
    let extra = extra_inputs.iter().map(PathBuf::from).map(RunFile::input);
    let combined = ctx.inputs.iter().cloned().chain(extra);
    for (idx, src) in combined.enumerate() {
        ctx.begin(&src)?;
        let made = through_office(ctx, src.path(), "pdf", "pdf", idx).await?;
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
    run_blocking(move || pdf_editor::merge_pdfs(&inputs_owned, &dst_owned, |_| ())).await?;
    Ok(vec![first.after(dst)])
}

async fn run_split_node(ctx: &NodeCtx<'_>, ranges: &[[u32; 2]]) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let dir = ctx.scratch.join(format!("split_{}_{i}", ctx.node_idx));
        std::fs::create_dir_all(&dir).ok();
        let r: Vec<RangeInclusive<u32>> = ranges.iter().map(|[a, b]| *a..=*b).collect();
        let src_owned = src.path().to_path_buf();
        let dir_owned = dir.clone();
        let parts =
            run_blocking(move || pdf_editor::split_pdf(&src_owned, &r, &dir_owned, |_| ())).await?;
        let parts = parts.into_iter().zip(1..);
        outs.extend(parts.map(|(path, number)| src.part(number, path)));
    }
    Ok(outs)
}

/// The Crop node's switches that the pipeline acts on.
struct CropSpec {
    bbox: Option<[f32; 4]>,
    auto_detect: bool,
    apply_to_all_pages: bool,
    page_index: u32,
    auto_threshold: u8,
}

async fn run_crop_node(ctx: &NodeCtx<'_>, spec: CropSpec) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (i, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let resolved = resolve_crop_box(ctx, &spec, src.path(), i).await?;
        let out = ctx.scratch_pdf("crop", i);
        let src_owned = src.path().to_path_buf();
        let out_owned = out.clone();
        let target_all = spec.apply_to_all_pages;
        let page_idx = spec.page_index;
        tokio::task::spawn_blocking(move || {
            write_crop_box(&src_owned, &out_owned, resolved, target_all, page_idx)
        })
        .await
        .map_err(AppError::join)??;
        outs.push(src.after(out));
    }
    Ok(outs)
}

/// The box of the spec, or the one found on a render of the page (the
/// mupdf sidecar renders it into the run's folder).
async fn resolve_crop_box(
    ctx: &NodeCtx<'_>,
    spec: &CropSpec,
    src: &Path,
    input_idx: usize,
) -> AppResult<[f32; 4]> {
    use crate::services::crop::auto_detect_bbox_from_image;
    const AUTO_DETECT_DPI: u32 = 100;
    if !spec.auto_detect {
        return spec.bbox.ok_or_else(|| AppError::InvalidArgument {
            detail: "crop node: bbox required when auto_detect = false".into(),
        });
    }
    let auto_threshold = spec.auto_threshold;
    let png = ctx
        .scratch
        .join(format!("crop_probe_{}_{input_idx}.png", ctx.node_idx));
    let drawn = DrawnFile::of(src, ctx.scratch).await?;
    ctx.state
        .mupdf
        .render_page_to_png(
            &drawn,
            spec.page_index,
            &png,
            AUTO_DETECT_DPI,
            Some(ctx.cancel.clone()),
        )
        .await?;
    let png_clone = png.clone();
    let detected = tokio::task::spawn_blocking(move || {
        auto_detect_bbox_from_image(&png_clone, AUTO_DETECT_DPI, auto_threshold)
    })
    .await
    .map_err(AppError::join)?
    .map_err(AppError::from)?;
    Ok([detected.0, detected.1, detected.2, detected.3])
}

fn write_crop_box(
    src: &Path,
    out: &Path,
    resolved: [f32; 4],
    target_all: bool,
    page_idx: u32,
) -> AppResult<()> {
    let mut doc = crate::services::pdf_guard::load_guarded(src).map_err(AppError::pdf_load)?;
    let pages = doc.get_pages();
    let target_pages: Vec<u32> = if target_all {
        pages.keys().copied().collect()
    } else {
        vec![page_idx + 1]
    };
    for page_num in target_pages {
        if let Some(&page_id) = pages.get(&page_num) {
            set_crop_box(&mut doc, page_id, resolved);
        }
    }
    doc.compress();
    doc.save(out).map_err(AppError::from)?;
    Ok(())
}

fn set_crop_box(doc: &mut lopdf::Document, page_id: lopdf::ObjectId, resolved: [f32; 4]) {
    if let Some(obj) = doc.objects.get_mut(&page_id) {
        if let Ok(d) = obj.as_dict_mut() {
            let crop_array: Vec<lopdf::Object> = vec![
                lopdf::Object::Real(resolved[0]),
                lopdf::Object::Real(resolved[1]),
                lopdf::Object::Real(resolved[0] + resolved[2]),
                lopdf::Object::Real(resolved[1] + resolved[3]),
            ];
            d.set("CropBox", crop_array);
        }
    }
}

fn ocr_engine(engine: &crate::pipeline::dag::NodeOcrEngine) -> OcrEngine {
    match engine {
        crate::pipeline::dag::NodeOcrEngine::Tesseract => OcrEngine::Tesseract,
        crate::pipeline::dag::NodeOcrEngine::RapidOcr => OcrEngine::RapidOcr,
    }
}

fn ocr_node_options(
    engine: &crate::pipeline::dag::NodeOcrEngine,
    language: &str,
    dpi: u32,
    output: &NodeOcrOutputMode,
    deskew: bool,
    despeckle: bool,
) -> OcrOptions {
    OcrOptions {
        engine: ocr_engine(engine),
        language: language.to_string(),
        dpi,
        psm: 3,
        oem: 3,
        output: match output {
            NodeOcrOutputMode::SearchablePdf => OcrOutputMode::SearchablePdf,
            NodeOcrOutputMode::PdfPlusText => OcrOutputMode::PdfPlusText,
            NodeOcrOutputMode::TextOnly => OcrOutputMode::TextOnly,
        },
        deskew,
        despeckle,
        preserve_raster: true,
        pages: OcrPages::All,
    }
}

type OcrBackendPair = (Arc<dyn OcrBackend>, Option<Arc<dyn OcrBackend>>);

/// The primary OCR backend for an engine, plus the Tesseract fallback that
/// RapidOCR may retry with.
fn ocr_node_backends(state: &AppState, engine: OcrEngine) -> OcrBackendPair {
    match engine {
        OcrEngine::Tesseract => (state.tesseract.clone(), None),
        OcrEngine::RapidOcr => {
            #[cfg(windows)]
            {
                match state.rapidocr.backend.clone() {
                    Some(rapidocr) => (rapidocr, Some(state.tesseract.clone())),
                    None => (state.tesseract.clone(), None),
                }
            }
            #[cfg(not(windows))]
            {
                (state.tesseract.clone(), None)
            }
        }
    }
}

async fn run_ocr_node(ctx: &NodeCtx<'_>, opts: OcrOptions) -> AppResult<Vec<RunFile>> {
    let mut outs = Vec::new();
    for (idx, src) in ctx.inputs.iter().enumerate() {
        ctx.begin(src)?;
        let made = ocr_one(ctx, &opts, src.path(), idx).await?;
        outs.push(src.after(made));
    }
    Ok(outs)
}

async fn ocr_one(
    ctx: &NodeCtx<'_>,
    opts: &OcrOptions,
    src: &Path,
    idx: usize,
) -> AppResult<PathBuf> {
    // Mirror commands::ocr::ocr_pdf logic via the same service
    // composition. Delegates to commands::ocr::inject_text_layers so
    // the Delta W Type0 CIDFont path is the only OCR layer path.
    use crate::commands::ocr::{inject_word_layers, recognized_pages_to_text};

    let dst = ctx.scratch_pdf("ocr", idx);
    let doc_pages = {
        let doc = crate::services::pdf_guard::load_guarded(src)
            .map_err(crate::commands::ocr::load_error)?;
        doc.get_pages().len() as u32
    };
    let (backend, fallback) = ocr_node_backends(ctx.state, opts.engine);
    let pages = recognize_node_pages(ctx, opts, src, doc_pages, backend, fallback).await?;
    if matches!(opts.output, OcrOutputMode::TextOnly) {
        // TextOnly: write a sidecar .txt for the .pdf in scratch
        // and emit the .txt as the "output" of this node.
        let plain = recognized_pages_to_text(&pages);
        let txt = ctx.scratch.join(format!("ocr_{}_{idx}.txt", ctx.node_idx));
        std::fs::write(&txt, plain).map_err(AppError::from)?;
        return Ok(txt);
    }
    let pdf_in_b = src.to_path_buf();
    let pdf_out_b = dst.clone();
    let pages_b = pages.clone();
    let opts_b = opts.clone();
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        inject_word_layers(&pdf_in_b, &pdf_out_b, &opts_b, &pages_b)
    })
    .await
    .map_err(AppError::join)?
    .map_err(AppError::from)?;
    Ok(dst)
}

/// Recognizes with the primary backend. A failed RapidOCR run retries once
/// with the fallback; a cancellation never retries.
async fn recognize_node_pages(
    ctx: &NodeCtx<'_>,
    opts: &OcrOptions,
    pdf_in: &Path,
    doc_pages: u32,
    backend: Arc<dyn OcrBackend>,
    fallback: Option<Arc<dyn OcrBackend>>,
) -> AppResult<Vec<RecognizedOcrPage>> {
    let all_pages: Vec<u32> = (0..doc_pages).collect();
    let recognize = |backend: Arc<dyn OcrBackend>| {
        recognize_pdf_pages(
            OcrSource {
                pdf: pdf_in,
                rasters: ctx.scratch,
                pages: &all_pages,
            },
            PageCounter::silent(),
            opts,
            ctx.state.mupdf.clone(),
            backend,
            ctx.state.pool.clone(),
            ctx.cancel.clone(),
        )
    };
    match recognize(backend).await {
        Ok(pages) => Ok(pages),
        Err(AppError::Cancelled) => Err(AppError::Cancelled),
        Err(error) => {
            let Some(fallback) = usable_fallback(fallback, &opts.language) else {
                return Err(error);
            };
            tracing::warn!(
                target: "ocr",
                "RapidOCR pipeline node failed; retrying with Tesseract: {error}"
            );
            recognize(fallback).await
        }
    }
    .map_err(without_page)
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
    let date = Utc::now().format("%Y-%m-%d").to_string();
    let files = ctx.inputs.iter().enumerate();
    files
        .map(|(index, file)| {
            let date = &date;
            let name = OutputName::from_template(name_template, &Variables { file, index, date });
            ctx.save(file, folder, &name)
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
        assert_eq!(err.key(), "invalid_argument");
    }

    #[test]
    fn empty_selection_errors() {
        let err = resolve_open_file_paths(&[]).expect_err("empty selection must error");
        assert_eq!(err.key(), "invalid_argument");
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
        )
        .await
        .expect_err("missing open-file source must fail");

        assert_eq!(err.key(), "file_not_found");
    }
}

// Delta W: page_dimensions + ensure_helv_font now live in commands::ocr.rs
// (inject_text_layers shares them with the pipeline OCR node).
