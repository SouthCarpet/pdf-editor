// Phase 14 Task 73 — Pipeline DAG.
//
// A step with the options of a tool holds the option type of that tool, and
// the executor calls the function of the tool, so both do the same. The
// variant tags (`#[serde(tag = "type", rename_all = "snake_case")]`) match
// the xyflow node-type strings on the frontend (`compress`, `optimize`,
// `unlock`, ...).
//
// `Pipeline::topo_order()` returns a Kahn's-algorithm topological order
// and rejects cycles with `Reason::PipelineLoop`.

use crate::error::ErrorData;
use crate::error::Reason;
use serde::{Deserialize, Serialize};

use crate::commands::convert_export::ExportOptions;
use crate::commands::crop::CropOptions;
use crate::commands::optimize::OptimizeOptions;
use crate::pipeline::executor::node_label;
use crate::pipeline::stamp_step::StampOptions;
use crate::services::image_to_pdf::ImportPage;
use crate::services::ocr_engine::{OcrEngine, OcrOutputMode};
use crate::sidecars::ghostscript::CompressOptions;

#[derive(Debug, Clone, Deserialize, Serialize, specta::Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeKind {
    /// Compress via Ghostscript (`commands::compress`).
    Compress { options: CompressOptions },
    /// The stages of Optimize (`commands::optimize`).
    Optimize { options: OptimizeOptions },
    /// Decrypt via qpdf (Delta D: V=5 in-process AES-256 is deferred —
    /// pipeline currently funnels through the same qpdf-only path as the
    /// standalone Unlock tool).
    Unlock { password: Option<String> },
    /// Convert a PDF to another format (`commands::convert_export`).
    Convert {
        options: ExportOptions,
        /// A folder of the user for the files. None: they go to the next step.
        out_dir: Option<String>,
    },
    /// Convert pictures and office documents into PDFs. `extra_inputs` come
    /// after the files of the run.
    ConvertImport {
        extra_inputs: Vec<String>,
        /// The page around each picture (`services::image_to_pdf`).
        page: ImportPage,
    },
    /// Merge all inputs into a single PDF.
    Merge {},
    /// Split each input into the given inclusive ranges.
    Split { ranges: Vec<[u32; 2]> },
    /// Extract the given page numbers (1-based) into a single PDF.
    Extract { pages: Vec<u32> },
    /// Rotate per (page, angle) tuples.
    OrganizeRotate {
        rotations: Vec<[i64; 2]>, // [page, degrees]
    },
    /// Delete the given page numbers.
    OrganizeDelete { pages: Vec<u32> },
    /// Reorder pages to the given 1-based sequence.
    OrganizeReorder { new_order: Vec<u32> },
    /// Insert a blank page after `after_page_index` (0-based).
    OrganizeInsertBlank {
        after_page_index: u32,
        width: f32,
        height: f32,
    },
    /// Crop to a box or to the content of a page (`commands::crop`).
    Crop { options: CropOptions },
    /// OCR add-layer (a part of `OcrOptions`).
    Ocr {
        #[serde(default)]
        engine: OcrEngine,
        language: String,
        dpi: u32,
        output: OcrOutputMode,
    },
    /// Draws a saved stamp on the pages (`services::stamp_pages`).
    Stamp { options: StampOptions },
    /// A step of the presets of 1.1.0. It never ran, and it does not run now:
    /// the run stops before its first file. Stamp does this work.
    Watermark { text: String, opacity: f32 },
    /// Save current files into `dir` using `name_template` (supports
    /// `{stem}`, `{i}`, `{date}`, `{tool}`, `{ext}` placeholders). `{stem}` is
    /// the name of the input. A second file with one name gets ` (2)`.
    Save { dir: String, name_template: String },
    /// Open PDF files from disk via the frontend's native picker and feed
    /// them into the pipeline as source documents. The executor validates
    /// each path with the same document inspector used by `open_document`.
    OpenFile { paths: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct PipelineNode {
    pub id: String,
    pub kind: NodeKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct PipelineEdge {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct Pipeline {
    pub nodes: Vec<PipelineNode>,
    pub edges: Vec<PipelineEdge>,
}

/// Delta Y preflight warning: one is emitted for every edge `(from, to)`
/// where the downstream node `may_strip` an artifact the upstream node
/// `preserves`. The frontend pipeline editor reads this off
/// `PipelineRunReport.warnings` and draws an alert icon on the matching
/// edge so the user can fix the chain before running.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct PreservationWarning {
    pub from: String,
    pub to: String,
    /// Names of `Artifact` bits that would be lost. Stable, lowercase
    /// snake_case so the frontend can translate them.
    pub artifacts: Vec<String>,
}

/// One-per-input failure record returned alongside the report.
///
/// The row has the error as a failed command has it: its key and its values.
/// The front end translates the key, so a file that another program holds
/// shows the same text in a Pipeline row as in a save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct NodeError {
    pub input: String,
    pub error: ErrorData,
}

impl NodeError {
    pub fn of(input: String, error: &crate::error::AppError) -> Self {
        Self {
            input,
            error: ErrorData::of(error),
        }
    }
}

/// Final result of `pipeline_run_cmd` / `pipeline_run_on_folder_cmd`. The
/// frontend displays `output_paths` in the result table, `errors` in a
/// red panel, and `warnings` (preflight) as inline edge alerts before
/// the run starts.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Default)]
pub struct PipelineRunReport {
    pub output_paths: Vec<String>,
    /// The files that this run wrote and that are on the disk at its end,
    /// also after a failure or a cancel. An input is never one of them.
    pub files_written: u32,
    /// The files of this run that have a digital signature. The steps changed
    /// their content in the results, and the signed files stay as they are.
    pub signed_inputs: u32,
    pub success: usize,
    pub failed: usize,
    pub errors: Vec<NodeError>,
    pub warnings: Vec<PreservationWarning>,
}

impl Pipeline {
    /// Validate constraints that are not expressible through topological
    /// ordering alone.
    pub fn validate(&self) -> Result<(), Reason> {
        for node in &self.nodes {
            if matches!(&node.kind, NodeKind::OpenFile { .. })
                && self.edges.iter().any(|edge| edge.to == node.id)
            {
                return Err(Reason::PipelineOpenFirst);
            }
        }

        // Each part would work on the same files, and which step comes first
        // is the order in which the user added the steps. A loose OpenFile is
        // the worst case: it REPLACES the files of the run, so that order says
        // which files the other part changes.
        let parts = self.parts();
        if parts.len() > 1 {
            let steps = parts.iter().map(|step| node_label(&step.kind).into());
            return Err(Reason::PipelineParts {
                steps: steps.collect(),
            });
        }
        Ok(())
    }

    /// The first step of each part of the flow. The lines, read without their
    /// direction, join the steps of one part. `flowLines.ts` reads them in the
    /// same way, so the canvas says the same before the run.
    fn parts(&self) -> Vec<&PipelineNode> {
        use std::collections::{HashMap, HashSet};
        let ids = self.nodes.iter().map(|node| node.id.as_str());
        let mut part_of: HashMap<&str, &str> = ids.map(|id| (id, id)).collect();
        for edge in &self.edges {
            let ends = (part_of.get(&*edge.from), part_of.get(&*edge.to));
            if let (Some(&one), Some(&other)) = ends {
                let joined = part_of.values_mut().filter(|part| **part == other);
                joined.for_each(|part| *part = one);
            }
        }
        let mut seen = HashSet::new();
        let steps = self.nodes.iter();
        steps
            .filter(|node| seen.insert(part_of[node.id.as_str()]))
            .collect()
    }

    /// Kahn's algorithm topological sort. Returns the node IDs in order
    /// of execution. Bails on cycles (executor would otherwise deadlock).
    pub fn topo_order(&self) -> Result<Vec<String>, Reason> {
        use std::collections::{HashMap, HashSet, VecDeque};
        let mut in_deg: HashMap<&str, usize> =
            self.nodes.iter().map(|n| (n.id.as_str(), 0)).collect();
        for e in &self.edges {
            *in_deg.entry(e.to.as_str()).or_insert(0) += 1;
        }
        // Seed from self.nodes, NOT from in_deg.iter(). in_deg is a std
        // HashMap with RandomState, so iterating it yields a different order
        // on every run. With two or more roots that made the execution order
        // nondeterministic, and since an OpenFile node REPLACES the working
        // set rather than extending it, the same graph could compress and
        // save the right files on one run and copy the untouched originals on
        // the next. Node order is the order the user built the graph in,
        // which is stable and is what they would expect.
        let mut q: VecDeque<&str> = self
            .nodes
            .iter()
            .map(|n| n.id.as_str())
            .filter(|id| in_deg.get(id).copied() == Some(0))
            .collect();
        let mut order = Vec::new();
        let mut seen = HashSet::new();
        while let Some(id) = q.pop_front() {
            if !seen.insert(id) {
                continue;
            }
            order.push(id.to_string());
            for e in &self.edges {
                if e.from == id {
                    if let Some(d) = in_deg.get_mut(e.to.as_str()) {
                        *d -= 1;
                        if *d == 0 {
                            q.push_back(e.to.as_str());
                        }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() {
            return Err(Reason::PipelineLoop);
        }
        Ok(order)
    }
}
