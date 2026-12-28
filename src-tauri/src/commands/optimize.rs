// Phase 9 Task 53 — Optimize tool (modular pipeline).
//
// Each chosen option is a stage in a chain of PDFs (`OptimizeRun::stages`).
// The tool, its estimate and the Pipeline step call that one function. The
// stage files are in a folder of the run in the app work folder
// (`AppState::work_folder`), never in the OS temp folder: the start cleanup
// and its retry cover them. The last stage replaces the output through
// `WorkFolder::commit`. The order:
//
//   1. flatten_annotations (the steps of "Save to send",
//      `commands/flatten.rs`; the form fields go into the page only with
//      flatten_include_forms)
//   2. subset_fonts (mutool clean -gggg -S)
//   3. strip_metadata / remove_form_data (lopdf). It writes the file with no
//      object streams, so it comes before the next stage.
//   4. object_streams / remove_unused (qpdf)
//   5. convert_pdfa (Ghostscript). It comes after the clean-up, because a
//      PDF/A with no XMP is no PDF/A.
//   6. linearize (qpdf), last, because each other stage would undo it.
//
// before_bytes/after_bytes let the React layer render "Saved X%".
use crate::app_state::AppState;
use crate::commands::flatten::flatten_for_tool;
use crate::error::{AppError, AppResult};
use crate::sidecars::qpdf::RewriteParts;
use lopdf::{Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::State;
use tokio_util::sync::CancellationToken;

pub const MAX_OPTIMIZE_DRY_RUN_BYTES: u64 = 25 * 1_000_000;
pub const OPTIMIZE_DRY_RUN_TIMEOUT: Duration = Duration::from_secs(20);

/// What Optimize does. The tool, its estimate and the Pipeline step share it.
#[derive(Debug, Clone, Default, Deserialize, Serialize, specta::Type)]
pub struct OptimizeOptions {
    pub linearize: bool,
    pub remove_unused: bool,
    pub subset_fonts: bool,
    pub object_streams: bool,
    pub strip_metadata: bool,
    pub flatten_annotations: bool,
    pub flatten_include_forms: bool,
    pub remove_form_data: bool,
    /// 1 = PDF/A-1b, 2 = PDF/A-2b, 3 = PDF/A-3b. None: no conversion.
    pub convert_pdfa: Option<u8>,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct OptimizeArgs {
    pub input: String,
    pub output: String,
    pub options: OptimizeOptions,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct OptimizeResult {
    pub output_paths: Vec<String>,
    pub before_bytes: u64,
    pub after_bytes: u64,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct EstimateArgs {
    pub input: String,
    pub options: OptimizeOptions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum EstimateMethod {
    DryRun,
    Heuristic,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct EstimateResult {
    pub current_bytes: u64,
    pub estimated_bytes: u64,
    pub method: EstimateMethod,
    pub details: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PdfInventory {
    pub total_bytes: u64,
    pub image_streams: Vec<ImageInventory>,
    pub has_object_streams: bool,
    pub unreferenced_objects: usize,
    pub object_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageInventory {
    pub stream_bytes: u64,
    pub dpi: Option<f64>,
}

/// Conservative fallback used when a real dry run is too expensive or fails.
/// New object streams save 10% of non-image bytes (2% if already present),
/// removal saves the reachable-object ratio capped at 15%, font subsetting 3%,
/// metadata 1%, and form data 0.5%. Combined structural savings are capped at
/// 25% so independent signals cannot over-promise.
pub fn estimate_from_inventory(
    inventory: &PdfInventory,
    options: &OptimizeOptions,
) -> EstimateResult {
    let image_bytes = inventory
        .image_streams
        .iter()
        .map(|image| image.stream_bytes)
        .sum::<u64>()
        .min(inventory.total_bytes);
    let structural_bytes = inventory.total_bytes.saturating_sub(image_bytes);
    let mut structural_rate = 0.0_f64;
    let mut details = Vec::new();

    if options.object_streams {
        let rate = if inventory.has_object_streams {
            0.02
        } else {
            0.10
        };
        structural_rate += rate;
        details.push(format!(
            "object streams: {:.0}% of non-image bytes",
            rate * 100.0
        ));
    }
    if options.remove_unused && inventory.object_count > 0 {
        let rate =
            (inventory.unreferenced_objects as f64 / inventory.object_count as f64).min(0.15);
        structural_rate += rate;
        details.push(format!(
            "unreferenced objects: {:.1}% of non-image bytes",
            rate * 100.0
        ));
    }
    if options.subset_fonts {
        structural_rate += 0.03;
        details.push("font subsetting: 3% of non-image bytes".into());
    }
    if options.strip_metadata {
        structural_rate += 0.01;
        details.push("metadata: 1% of non-image bytes".into());
    }
    if options.remove_form_data {
        structural_rate += 0.005;
        details.push("form data: 0.5% of non-image bytes".into());
    }

    let saved = (structural_bytes as f64 * structural_rate.min(0.25)).round() as u64;
    EstimateResult {
        current_bytes: inventory.total_bytes,
        estimated_bytes: inventory.total_bytes.saturating_sub(saved),
        method: EstimateMethod::Heuristic,
        details,
    }
}

fn dry_run_result(current_bytes: u64, estimated_bytes: u64) -> EstimateResult {
    EstimateResult {
        current_bytes,
        estimated_bytes,
        method: EstimateMethod::DryRun,
        details: vec![format!(
            "temporary output measured: {estimated_bytes} bytes"
        )],
    }
}

#[tauri::command]
#[specta::specta]
pub async fn optimize_pdf_cmd(
    state: State<'_, AppState>,
    args: OptimizeArgs,
) -> AppResult<OptimizeResult> {
    optimize_pdf(&state, args).await
}

/// The body of `optimize_pdf_cmd`, callable without Tauri (tests).
pub(crate) async fn optimize_pdf(
    state: &AppState,
    args: OptimizeArgs,
) -> AppResult<OptimizeResult> {
    let input = PathBuf::from(&args.input);
    let output = PathBuf::from(&args.output);
    let before_bytes = file_len(&input)?;
    state.job_started(&args.job_id);
    let folder = state.work_folder("optimize")?;
    let token = state.cancellation.register(&args.job_id);

    let run = OptimizeRun {
        state,
        options: &args.options,
        scratch: folder.path(),
        cancel: token,
    };
    let staged = run.stages(&input).await;
    state.cancellation.forget(&args.job_id);
    let committed = staged.and_then(|last| commit_last_stage(&folder, &last, &input, &output));
    folder.finish_with(committed)?;

    let after_bytes = file_len(&output)?;
    Ok(OptimizeResult {
        output_paths: vec![args.output],
        before_bytes,
        after_bytes,
    })
}

/// One run of Optimize over one file.
pub(crate) struct OptimizeRun<'a> {
    pub state: &'a AppState,
    pub options: &'a OptimizeOptions,
    /// The folder for the stage files: a work folder, or a folder in it.
    pub scratch: &'a Path,
    pub cancel: CancellationToken,
}

impl OptimizeRun<'_> {
    /// Runs each chosen stage and returns the last stage file (the input when
    /// no stage ran).
    pub async fn stages(&self, input: &Path) -> AppResult<PathBuf> {
        let current = self.content_stages(input.to_path_buf()).await?;
        self.structure_stages(current).await
    }

    fn token(&self) -> Option<CancellationToken> {
        Some(self.cancel.clone())
    }

    /// The stages that change what is on the pages.
    async fn content_stages(&self, mut current: PathBuf) -> AppResult<PathBuf> {
        let (state, options) = (self.state, self.options);
        if options.flatten_annotations {
            let next = self.scratch.join("flat.pdf");
            let with_fields = options.flatten_include_forms;
            flatten_for_tool(state, &current, &next, with_fields, self.cancel.clone()).await?;
            current = next;
        }
        if options.subset_fonts {
            let next = self.scratch.join("subset.pdf");
            let subset = state
                .mupdf
                .clean_subset_fonts(&current, &next, self.token());
            subset.await?;
            current = next;
        }
        Ok(current)
    }

    /// The stages that change how the file is written.
    async fn structure_stages(&self, current: PathBuf) -> AppResult<PathBuf> {
        let (state, options) = (self.state, self.options);
        let mut current = clean_up(options, &current, self.scratch).await?;
        if options.object_streams || options.remove_unused {
            let next = self.scratch.join("objects.pdf");
            let parts = RewriteParts {
                object_streams: options.object_streams,
                remove_unused: options.remove_unused,
            };
            let rewritten = state.qpdf.rewrite(&current, &next, parts, self.token());
            rewritten.await?;
            current = next;
        }
        if let Some(version) = options.convert_pdfa {
            let next = self.scratch.join("pdfa.pdf");
            let converted = state
                .gs
                .convert_to_pdfa(&current, &next, version, self.token());
            converted.await?;
            current = next;
        }
        if options.linearize {
            let next = self.scratch.join("linearized.pdf");
            let linearized = state.qpdf.linearize(&current, &next, self.token());
            linearized.await?;
            current = next;
        }
        Ok(current)
    }
}

/// Puts the last stage file at `output` with an atomic replace. A run with
/// no stage copies the input as it is.
fn commit_last_stage(
    folder: &crate::util::work_dir::WorkFolder,
    last: &Path,
    input: &Path,
    output: &Path,
) -> AppResult<()> {
    if last == input {
        return crate::util::atomic_write::copy_replace(input, output).map_err(AppError::from);
    }
    folder.commit(last, output)
}

#[tauri::command]
#[specta::specta]
pub async fn estimate_optimize_cmd(
    state: State<'_, AppState>,
    args: EstimateArgs,
) -> AppResult<EstimateResult> {
    estimate_optimize(&state, args).await
}

/// The body of `estimate_optimize_cmd`, callable without Tauri (tests).
pub(crate) async fn estimate_optimize(
    state: &AppState,
    args: EstimateArgs,
) -> AppResult<EstimateResult> {
    let input = PathBuf::from(&args.input);
    let current_bytes = std::fs::metadata(&input).map_err(AppError::from)?.len();
    let inventory_input = input.clone();
    let inventory =
        tokio::task::spawn_blocking(move || inventory_from_pdf(&inventory_input, current_bytes))
            .await
            .map_err(AppError::join)??;

    if current_bytes <= MAX_OPTIMIZE_DRY_RUN_BYTES {
        let dry_run = tokio::time::timeout(
            OPTIMIZE_DRY_RUN_TIMEOUT,
            run_optimize_dry_run(state, &input, &args.options),
        )
        .await;
        if let Ok(Ok(estimated_bytes)) = dry_run {
            return Ok(dry_run_result(current_bytes, estimated_bytes));
        }
    }

    let mut result = estimate_from_inventory(&inventory, &args.options);
    result
        .details
        .push(if current_bytes > MAX_OPTIMIZE_DRY_RUN_BYTES {
            "dry run skipped: input exceeds 25 MB".into()
        } else {
            "dry run failed or exceeded 20 seconds".into()
        });
    Ok(result)
}

pub(super) async fn run_optimize_dry_run(
    state: &AppState,
    input: &Path,
    options: &OptimizeOptions,
) -> AppResult<u64> {
    let folder = state.work_folder("optimize-estimate")?;
    let run = OptimizeRun {
        state,
        options,
        scratch: folder.path(),
        cancel: CancellationToken::new(),
    };
    let measured = run.stages(input).await.and_then(|last| file_len(&last));
    folder.finish_with(measured)
}

fn file_len(path: &Path) -> AppResult<u64> {
    std::fs::metadata(path)
        .map(|metadata| metadata.len())
        .map_err(AppError::from)
}

fn apply_lopdf_cleanup(
    input: &Path,
    output: &Path,
    strip: bool,
    remove_form: bool,
) -> AppResult<()> {
    let mut doc = crate::services::pdf_guard::load_guarded(input).map_err(AppError::pdf_load)?;
    if strip {
        doc.trailer.remove(b"Info");
        if let Ok(catalog_id) = doc.trailer.get(b"Root").and_then(Object::as_reference) {
            if let Some(Ok(catalog)) = doc.objects.get_mut(&catalog_id).map(Object::as_dict_mut) {
                catalog.remove(b"Metadata");
            }
        }
    }
    if remove_form {
        if let Ok(catalog_id) = doc.trailer.get(b"Root").and_then(Object::as_reference) {
            if let Some(Ok(catalog)) = doc.objects.get_mut(&catalog_id).map(Object::as_dict_mut) {
                catalog.remove(b"AcroForm");
            }
        }
    }
    doc.compress();
    crate::util::atomic_write::save_pdf(&mut doc, output).map_err(AppError::from)
}

fn inventory_from_pdf(path: &Path, total_bytes: u64) -> AppResult<PdfInventory> {
    let doc = crate::services::pdf_guard::load_guarded(path).map_err(AppError::pdf_load)?;
    Ok(inventory_from_document(&doc, total_bytes))
}

fn inventory_from_document(doc: &Document, total_bytes: u64) -> PdfInventory {
    let image_streams = doc
        .objects
        .values()
        .filter_map(|object| match object {
            Object::Stream(stream)
                if stream.dict.has_type(b"XObject")
                    && stream.dict.get(b"Subtype").and_then(Object::as_name).ok()
                        == Some(b"Image") =>
            {
                let dpi = stream
                    .dict
                    .get(b"DPI")
                    .or_else(|_| stream.dict.get(b"XResolution"))
                    .ok()
                    .and_then(|value| value.as_float().ok())
                    .map(f64::from);
                Some(ImageInventory {
                    stream_bytes: stream.content.len() as u64,
                    dpi,
                })
            }
            _ => None,
        })
        .collect();
    let has_object_streams = doc
        .objects
        .values()
        .any(|object| matches!(object, Object::Stream(stream) if stream.dict.has_type(b"ObjStm")));
    let mut reachable = HashSet::new();
    collect_references(
        &Object::Dictionary(doc.trailer.clone()),
        doc,
        &mut reachable,
    );

    PdfInventory {
        total_bytes,
        image_streams,
        has_object_streams,
        unreferenced_objects: doc.objects.len().saturating_sub(reachable.len()),
        object_count: doc.objects.len(),
    }
}

fn collect_references(object: &Object, doc: &Document, reachable: &mut HashSet<ObjectId>) {
    match object {
        Object::Reference(id) => {
            if !reachable.insert(*id) {
                return;
            }
            if let Some(referenced) = doc.objects.get(id) {
                collect_references(referenced, doc, reachable);
            }
        }
        Object::Array(items) => {
            for item in items {
                collect_references(item, doc, reachable);
            }
        }
        Object::Dictionary(dict) => {
            for (_, value) in dict.iter() {
                collect_references(value, doc, reachable);
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter() {
                collect_references(value, doc, reachable);
            }
        }
        _ => {}
    }
}

/// Removes the metadata and the form data that the user chose. The input stays
/// the current file when neither is chosen.
async fn clean_up(options: &OptimizeOptions, current: &Path, scratch: &Path) -> AppResult<PathBuf> {
    let (strip, remove_form) = (options.strip_metadata, options.remove_form_data);
    if !(strip || remove_form) {
        return Ok(current.to_path_buf());
    }
    let (source, next) = (current.to_path_buf(), scratch.join("clean.pdf"));
    let output = next.clone();
    tokio::task::spawn_blocking(move || apply_lopdf_cleanup(&source, &output, strip, remove_form))
        .await
        .map_err(AppError::join)??;
    Ok(next)
}

#[cfg(test)]
mod estimate_tests {
    use super::*;

    fn options() -> OptimizeOptions {
        OptimizeOptions::default()
    }

    // Contract (brief 119-CC1): metadata-only and forms-only cleanup use
    // clean.pdf; with neither option, keep the input and create no output.
    fn cleanup_input(scratch: &Path) -> PathBuf {
        use lopdf::dictionary;
        let mut doc = Document::with_version("1.7");
        let root = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "AcroForm" => dictionary! { "Fields" => Vec::<Object>::new() },
        });
        let info = doc.add_object(dictionary! { "Title" => Object::string_literal("Keep source") });
        doc.trailer.set("Root", root);
        doc.trailer.set("Info", info);
        let input = scratch.join("input.pdf");
        doc.save(&input).unwrap();
        input
    }

    #[tokio::test]
    async fn clean_up_metadata_only_uses_clean_pdf_without_info() {
        let scratch = tempfile::tempdir().unwrap();
        let input = cleanup_input(scratch.path());
        let source = std::fs::read(&input).unwrap();
        let mut selected = options();
        selected.strip_metadata = true;

        let result = clean_up(&selected, &input, scratch.path()).await.unwrap();

        assert_eq!(result, scratch.path().join("clean.pdf"));
        let cleaned = crate::services::pdf_guard::load_guarded(&result).unwrap();
        assert!(!cleaned.trailer.has(b"Info"));
        assert!(cleaned.catalog().unwrap().has(b"AcroForm"));
        assert_eq!(std::fs::read(&input).unwrap(), source);
    }

    #[tokio::test]
    async fn clean_up_forms_only_uses_clean_pdf_without_form_data() {
        let scratch = tempfile::tempdir().unwrap();
        let input = cleanup_input(scratch.path());
        let source = std::fs::read(&input).unwrap();
        let mut selected = options();
        selected.remove_form_data = true;

        let result = clean_up(&selected, &input, scratch.path()).await.unwrap();

        assert_eq!(result, scratch.path().join("clean.pdf"));
        let cleaned = crate::services::pdf_guard::load_guarded(&result).unwrap();
        assert!(!cleaned.catalog().unwrap().has(b"AcroForm"));
        assert!(cleaned.trailer.has(b"Info"));
        assert_eq!(std::fs::read(&input).unwrap(), source);
    }

    #[tokio::test]
    async fn clean_up_without_cleanup_options_keeps_input_and_skips_clean_pdf() {
        let scratch = tempfile::tempdir().unwrap();
        let input = cleanup_input(scratch.path());
        let source = std::fs::read(&input).unwrap();

        let result = clean_up(&options(), &input, scratch.path()).await.unwrap();

        assert_eq!(result, input);
        assert!(!scratch.path().join("clean.pdf").exists());
        assert_eq!(std::fs::read(&input).unwrap(), source);
    }
    #[test]
    fn heuristic_new_object_streams_save_ten_percent_of_non_image_bytes() {
        let inventory = PdfInventory {
            total_bytes: 1_000_000,
            image_streams: vec![ImageInventory {
                stream_bytes: 400_000,
                dpi: Some(300.0),
            }],
            has_object_streams: false,
            unreferenced_objects: 0,
            object_count: 100,
        };
        let mut selected = options();
        selected.object_streams = true;

        let result = estimate_from_inventory(&inventory, &selected);

        assert_eq!(
            result.estimated_bytes, 940_000,
            "10% applies only to the 600,000 non-image bytes"
        );
        assert_eq!(result.method, EstimateMethod::Heuristic);
    }

    #[test]
    fn heuristic_combined_structural_savings_are_capped_at_twenty_five_percent() {
        let inventory = PdfInventory {
            total_bytes: 1_000_000,
            image_streams: vec![],
            has_object_streams: false,
            unreferenced_objects: 50,
            object_count: 100,
        };
        let mut selected = options();
        selected.object_streams = true;
        selected.remove_unused = true;
        selected.subset_fonts = true;
        selected.strip_metadata = true;
        selected.remove_form_data = true;

        let result = estimate_from_inventory(&inventory, &selected);

        assert_eq!(
            result.estimated_bytes, 750_000,
            "the fallback must not promise more than 25% structural savings"
        );
    }

    #[test]
    fn dry_run_result_uses_measured_sizes_without_clamping_growth() {
        let result = dry_run_result(1_000, 1_125);

        assert_eq!(result.current_bytes, 1_000);
        assert_eq!(
            result.estimated_bytes, 1_125,
            "a real dry run may reveal that optimization grows the file"
        );
        assert_eq!(result.method, EstimateMethod::DryRun);
    }
}
