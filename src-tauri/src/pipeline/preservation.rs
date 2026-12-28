// Phase 14 Task 73 — Delta Y preservation contracts.
//
// Each `NodeKind` declares a `PreservationContract` describing which
// artifacts of the upstream document the node preserves on output and
// which artifacts it MAY strip (depending on its options). The
// pipeline executor runs a preflight pass over the topo-ordered graph
// and emits a warning for every edge `(from, to)` where:
//
//     bits = from.preservation.preserves & to.preservation.may_strip
//
// is non-empty. Those bits are artifacts the upstream might produce
// that the downstream will silently drop. The frontend pipeline editor
// reads the warnings off `PipelineRunReport` and draws caution icons
// on the matching edges.
//
// The matrix is sourced from the Delta Y preservation table in the
// implementation plan (see `## VAULT DELTAS / Y. Cross-tool coherence`).

use bitflags::bitflags;

bitflags! {
    /// Document-level artifacts tracked by Delta Y. Each NodeKind both
    /// `preserves` and (potentially) `may_strip` a subset of these.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Artifact: u32 {
        const TEXT_LAYER       = 1 << 0;
        const ANNOTATIONS      = 1 << 1;
        const FORM_FIELDS      = 1 << 2;
        const BOOKMARKS        = 1 << 3;
        const EMBEDDED_FONTS   = 1 << 4;
        const PDFA_COMPLIANCE  = 1 << 5;
        const LINEARIZATION    = 1 << 6;
    }
}

/// One preservation contract per `NodeKind`. `preserves` = artifacts the
/// node is GUARANTEED to keep when present on input. `may_strip` =
/// artifacts the node is permitted to remove depending on its options.
#[derive(Debug, Clone, Copy)]
pub struct PreservationContract {
    pub preserves: Artifact,
    pub may_strip: Artifact,
}

impl PreservationContract {
    /// `always` stays in the file. Each option says whether its artifact stays.
    fn of_options(always: Artifact, options: [(Artifact, bool); 5]) -> Self {
        let mut contract = Self::new(always, Artifact::empty());
        for (artifact, stays) in options {
            contract.preserves.set(artifact, stays);
            contract.may_strip.set(artifact, !stays);
        }
        contract
    }

    pub const fn new(preserves: Artifact, may_strip: Artifact) -> Self {
        Self {
            preserves,
            may_strip,
        }
    }
}

impl crate::pipeline::dag::NodeKind {
    /// Delta Y preservation contract for this node variant. Per the matrix
    /// rules: pure structural ops preserve everything except linearization
    /// (which always needs a rebuild); compress/optimize have option-driven
    /// strip behavior; convert export and OCR are documented strippers.
    pub fn preservation(&self) -> PreservationContract {
        use crate::commands::convert_export::ExportFormat;
        use crate::pipeline::dag::NodeKind;

        // Linearization is destroyed by ANY non-Optimize page-content
        // re-write, so it is included in `may_strip` for every modify
        // node unless that node is the dedicated Linearize step. We bake
        // this into the per-variant table below.
        match self {
            // ----- Modify nodes -----
            NodeKind::Compress { .. } => PreservationContract::new(
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::BOOKMARKS
                    | Artifact::EMBEDDED_FONTS,
                // GS Maximum may strip tagged content; Custom paths may
                // break PDF/A; linearization is rebuilt by GS internally
                // but the safe assumption is "no". Embedded fonts may be
                // re-subset.
                Artifact::PDFA_COMPLIANCE | Artifact::LINEARIZATION | Artifact::EMBEDDED_FONTS,
            ),
            NodeKind::Optimize { options } => {
                let fields_into_page = options.flatten_annotations && options.flatten_include_forms;
                PreservationContract::of_options(
                    Artifact::TEXT_LAYER | Artifact::EMBEDDED_FONTS,
                    [
                        (Artifact::ANNOTATIONS, !options.flatten_annotations),
                        (
                            Artifact::FORM_FIELDS,
                            !(options.remove_form_data || fields_into_page),
                        ),
                        (Artifact::BOOKMARKS, !options.strip_metadata),
                        (Artifact::LINEARIZATION, options.linearize),
                        (Artifact::PDFA_COMPLIANCE, options.convert_pdfa.is_some()),
                    ],
                )
            }
            NodeKind::Unlock { .. } => PreservationContract::new(
                // qpdf decrypt rebuilds the file but preserves every
                // logical artifact; encryption itself is gone by design.
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::BOOKMARKS
                    | Artifact::EMBEDDED_FONTS
                    | Artifact::PDFA_COMPLIANCE,
                Artifact::LINEARIZATION,
            ),
            NodeKind::Convert { options, .. } => match options.format {
                ExportFormat::PdfA => PreservationContract::new(
                    Artifact::TEXT_LAYER
                        | Artifact::ANNOTATIONS
                        | Artifact::FORM_FIELDS
                        | Artifact::BOOKMARKS
                        | Artifact::EMBEDDED_FONTS
                        | Artifact::PDFA_COMPLIANCE,
                    Artifact::LINEARIZATION,
                ),
                // Raster + plain-text + office formats produce a non-PDF
                // file; all PDF artifacts are gone by definition.
                _ => PreservationContract::new(
                    Artifact::empty(),
                    Artifact::TEXT_LAYER
                        | Artifact::ANNOTATIONS
                        | Artifact::FORM_FIELDS
                        | Artifact::BOOKMARKS
                        | Artifact::EMBEDDED_FONTS
                        | Artifact::PDFA_COMPLIANCE
                        | Artifact::LINEARIZATION,
                ),
            },
            NodeKind::ConvertImport { .. } => PreservationContract::new(
                // Image / office -> PDF cannot preserve text/annot/form
                // artifacts from the input because the input is not a PDF.
                Artifact::empty(),
                Artifact::empty(),
            ),
            NodeKind::Merge {} => PreservationContract::new(
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::EMBEDDED_FONTS,
                // Merge concatenates outlines with prefix collisions and
                // breaks linearization; PDF/A only survives if every input
                // is PDF/A.
                Artifact::BOOKMARKS | Artifact::LINEARIZATION | Artifact::PDFA_COMPLIANCE,
            ),
            NodeKind::Split { .. } => PreservationContract::new(
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::EMBEDDED_FONTS
                    | Artifact::BOOKMARKS,
                Artifact::LINEARIZATION | Artifact::PDFA_COMPLIANCE,
            ),
            NodeKind::Extract { .. } => PreservationContract::new(
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::EMBEDDED_FONTS,
                Artifact::BOOKMARKS | Artifact::LINEARIZATION | Artifact::PDFA_COMPLIANCE,
            ),
            NodeKind::OrganizeRotate { .. }
            | NodeKind::OrganizeDelete { .. }
            | NodeKind::OrganizeReorder { .. }
            | NodeKind::OrganizeInsertBlank { .. } => PreservationContract::new(
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::BOOKMARKS
                    | Artifact::EMBEDDED_FONTS,
                Artifact::LINEARIZATION | Artifact::PDFA_COMPLIANCE,
            ),
            NodeKind::Crop { .. } => PreservationContract::new(
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::BOOKMARKS
                    | Artifact::EMBEDDED_FONTS,
                // Crop just rewrites /CropBox; PDF/A may break in the
                // MediaBox vs CropBox edge case.
                Artifact::LINEARIZATION | Artifact::PDFA_COMPLIANCE,
            ),
            NodeKind::Ocr { .. } => PreservationContract::new(
                // OCR adds an invisible text layer + Type0 font. It
                // preserves everything else but typically makes the doc
                // non-PDF/A conformant.
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::BOOKMARKS
                    | Artifact::EMBEDDED_FONTS,
                Artifact::PDFA_COMPLIANCE | Artifact::LINEARIZATION,
            ),
            NodeKind::Watermark { .. } => PreservationContract::new(
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::BOOKMARKS,
                Artifact::EMBEDDED_FONTS | Artifact::PDFA_COMPLIANCE | Artifact::LINEARIZATION,
            ),
            NodeKind::Save { .. } => PreservationContract::new(
                // A file copy preserves everything bit-for-bit.
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::BOOKMARKS
                    | Artifact::EMBEDDED_FONTS
                    | Artifact::PDFA_COMPLIANCE
                    | Artifact::LINEARIZATION,
                Artifact::empty(),
            ),
            NodeKind::OpenFile { .. } => PreservationContract::new(
                // Opening a file from disk is a pure read; nothing is
                // rewritten, so nothing is stripped.
                Artifact::TEXT_LAYER
                    | Artifact::ANNOTATIONS
                    | Artifact::FORM_FIELDS
                    | Artifact::BOOKMARKS
                    | Artifact::EMBEDDED_FONTS
                    | Artifact::PDFA_COMPLIANCE
                    | Artifact::LINEARIZATION,
                Artifact::empty(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::convert_export::{ExportFormat, ExportOptions};
    use crate::commands::optimize::OptimizeOptions;
    use crate::pipeline::dag::NodeKind;
    use crate::services::ocr_engine::OcrOutputMode;
    use crate::sidecars::ghostscript::CompressOptions;

    fn optimize(
        flatten: bool,
        remove_form: bool,
        strip: bool,
        lin: bool,
        pdfa: Option<u8>,
    ) -> NodeKind {
        NodeKind::Optimize {
            options: OptimizeOptions {
                linearize: lin,
                strip_metadata: strip,
                flatten_annotations: flatten,
                remove_form_data: remove_form,
                convert_pdfa: pdfa,
                ..OptimizeOptions::default()
            },
        }
    }

    #[test]
    fn optimize_flatten_strips_annotations() {
        let n = optimize(true, false, false, false, None);
        assert!(n.preservation().may_strip.contains(Artifact::ANNOTATIONS));
        assert!(!n.preservation().preserves.contains(Artifact::ANNOTATIONS));
    }

    #[test]
    fn optimize_flatten_strips_form_fields_only_with_its_option() {
        let with = |flatten: bool, include: bool| {
            let mut node = optimize(flatten, false, false, false, None);
            if let NodeKind::Optimize { options } = &mut node {
                options.flatten_include_forms = include;
            }
            node.preservation()
                .may_strip
                .contains(Artifact::FORM_FIELDS)
        };
        assert!(with(true, true));
        assert!(!with(true, false));
        // The option is under a switch that is off.
        assert!(!with(false, true));
    }

    #[test]
    fn optimize_remove_form_strips_form_fields() {
        let n = optimize(false, true, false, false, None);
        assert!(n.preservation().may_strip.contains(Artifact::FORM_FIELDS));
        assert!(!n.preservation().preserves.contains(Artifact::FORM_FIELDS));
    }

    #[test]
    fn optimize_linearize_preserves_linearization() {
        let n = optimize(false, false, false, true, None);
        assert!(n.preservation().preserves.contains(Artifact::LINEARIZATION));
        assert!(!n.preservation().may_strip.contains(Artifact::LINEARIZATION));
    }

    #[test]
    fn optimize_pdfa_preserves_pdfa_compliance() {
        let n = optimize(false, false, false, false, Some(2));
        assert!(n
            .preservation()
            .preserves
            .contains(Artifact::PDFA_COMPLIANCE));
    }

    #[test]
    fn merge_strips_linearization() {
        let n = NodeKind::Merge {};
        assert!(n.preservation().may_strip.contains(Artifact::LINEARIZATION));
        // Annotations / forms / text layer survive Merge.
        assert!(n.preservation().preserves.contains(Artifact::ANNOTATIONS));
        assert!(n.preservation().preserves.contains(Artifact::FORM_FIELDS));
        assert!(n.preservation().preserves.contains(Artifact::TEXT_LAYER));
    }

    fn convert(format: ExportFormat) -> NodeKind {
        NodeKind::Convert {
            options: ExportOptions::of(format),
            out_dir: None,
        }
    }

    #[test]
    fn convert_raster_strips_everything_pdf() {
        let n = convert(ExportFormat::Png);
        let p = n.preservation();
        assert_eq!(p.preserves, Artifact::empty());
        assert!(p.may_strip.contains(Artifact::TEXT_LAYER));
        assert!(p.may_strip.contains(Artifact::ANNOTATIONS));
    }

    #[test]
    fn convert_pdfa_preserves_text_and_pdfa() {
        let n = convert(ExportFormat::PdfA);
        let p = n.preservation();
        assert!(p.preserves.contains(Artifact::TEXT_LAYER));
        assert!(p.preserves.contains(Artifact::PDFA_COMPLIANCE));
    }

    #[test]
    fn save_preserves_everything() {
        let n = NodeKind::Save {
            dir: "/tmp".into(),
            name_template: "{stem}.pdf".into(),
        };
        let p = n.preservation();
        assert_eq!(p.may_strip, Artifact::empty());
        assert!(p.preserves.contains(Artifact::PDFA_COMPLIANCE));
    }

    #[test]
    fn ocr_strips_pdfa_compliance() {
        let n = NodeKind::Ocr {
            engine: Default::default(),
            language: "eng".into(),
            dpi: 300,
            output: OcrOutputMode::SearchablePdf,
        };
        assert!(n
            .preservation()
            .may_strip
            .contains(Artifact::PDFA_COMPLIANCE));
        assert!(n.preservation().preserves.contains(Artifact::TEXT_LAYER));
    }

    #[test]
    fn open_file_preserves_everything() {
        let n = NodeKind::OpenFile {
            paths: vec!["C:\\docs\\a.pdf".into()],
        };
        let p = n.preservation();
        assert_eq!(p.may_strip, Artifact::empty());
        assert!(p.preserves.contains(Artifact::PDFA_COMPLIANCE));
        assert!(p.preserves.contains(Artifact::LINEARIZATION));
    }

    #[test]
    fn compress_preserves_text_and_annotations() {
        let n = NodeKind::Compress {
            options: CompressOptions::default(),
        };
        let p = n.preservation();
        assert!(p.preserves.contains(Artifact::TEXT_LAYER));
        assert!(p.preserves.contains(Artifact::ANNOTATIONS));
    }
}
