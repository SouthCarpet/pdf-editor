// Phase 14 - frontend NodeKind definitions.
//
// Mirrors `src-tauri/src/pipeline/dag.rs::NodeKind`. The `type` discriminant
// must match the snake_case Rust serde tag verbatim - the Rust executor
// dispatches on it after `serde_json` deserializes the pipeline payload.

import type { TFunction } from "i18next";
import type { NodeKind, StampOptions } from "@/bindings";
import {
  DEFAULT_COMPRESS_OPTIONS,
  DEFAULT_CONVERT_EXPORT_OPTIONS,
  DEFAULT_CONVERT_IMPORT_OPTIONS,
  DEFAULT_CROP_OPTIONS,
  DEFAULT_OCR_OPTIONS,
  DEFAULT_OPTIMIZE_OPTIONS,
  DEFAULT_SPLIT_OPTIONS,
  DEFAULT_UNLOCK_OPTIONS,
  toCropOptions,
  toExportOptions,
  type CompressOptionsValue,
  type ConvertExportOptionsValue,
  type ConvertImportOptionsValue,
  type CropOptionsValue,
  type OcrOptionsValue,
  type OptimizeOptionsValue,
  type SplitOptionsValue,
  type UnlockOptionsValue,
} from "@/components/tools/options/defaults";
import type { ExtractOptionsValue } from "@/components/tools/options/ExtractOptions";
import { DEFAULT_EXTRACT_OPTIONS } from "@/components/tools/options/ExtractOptions";
import i18n from "@/i18n";
import { firstOcrLanguages } from "@/lib/ocrLanguages";
import { readPageList } from "@/lib/pageList";
import { useAppStore } from "@/stores/appStore";
import { useOcrBackendsStore } from "@/stores/ocrBackendsStore";
import { useSignatureStore } from "@/stores/signatureStore";

/** The languages that OCR of an open document starts with too: the last used
 * ones when Tesseract has them. */
function newOcrLanguage(): string {
  const { backends } = useOcrBackendsStore.getState();
  const installed = backends.find((backend) => backend.id === "tesseract")?.supported_languages;
  const lastUsed = useAppStore.getState().ocrLanguage;
  return firstOcrLanguages(installed ?? [], lastUsed, i18n.resolvedLanguage).join("+") || "eng";
}

export const DEFAULT_STAMP_OPTIONS: StampOptions = {
  stamp: "",
  spot: "bottom_right",
  width: 0.3,
  opacity: 1,
  pages: "all",
};

/** The name of the stamp now, also after a new name, and the pages. */
function stampSummary({ stamp, pages }: StampOptions, t: TFunction): string {
  if (stamp === "") return t("pipeline:node_summary.no_stamp");
  const { items, loaded } = useSignatureStore.getState();
  const saved = items.find((item) => item.id === stamp && item.kind === "stamp");
  if (!saved) return loaded ? t("pipeline:node_summary.stamp_gone") : "";
  const where = {
    all: t("pipeline:stamp.pages_all"),
    first: t("pipeline:stamp.pages_first"),
    last: t("pipeline:stamp.pages_last"),
  }[pages];
  return `${saved.name}, ${where}`;
}

export type NodeKindKey =
  | "open_file"
  | "compress"
  | "optimize"
  | "unlock"
  | "convert"
  | "convert_import"
  | "merge"
  | "split"
  | "extract"
  | "organize_rotate"
  | "organize_delete"
  | "organize_reorder"
  | "organize_insert_blank"
  | "crop"
  | "ocr"
  | "stamp"
  | "watermark"
  | "save";

// One union member per NodeKind. The shape is what gets sent to the Rust
// `Pipeline` payload (after a thin transform in toPipelinePayload below).
export type NodeKindPayload =
  | { kind: "open_file"; paths: string[] }
  | { kind: "compress"; options: CompressOptionsValue }
  | { kind: "optimize"; options: OptimizeOptionsValue }
  | { kind: "unlock"; options: UnlockOptionsValue }
  | { kind: "convert"; options: ConvertExportOptionsValue; out_dir?: string }
  | { kind: "convert_import"; extra_inputs: string[]; page: ConvertImportOptionsValue }
  | { kind: "merge" }
  | { kind: "split"; options: SplitOptionsValue }
  | { kind: "extract"; options: ExtractOptionsValue }
  | { kind: "organize_rotate"; rotations: Array<[number, number]> }
  | { kind: "organize_delete"; pages: number[] }
  | { kind: "organize_reorder"; new_order: number[] }
  | {
      kind: "organize_insert_blank";
      after_page_index: number;
      width: number;
      height: number;
    }
  | { kind: "crop"; options: CropOptionsValue }
  | { kind: "ocr"; options: OcrOptionsValue }
  | { kind: "stamp"; options: StampOptions }
  | { kind: "watermark"; text: string; opacity: number }
  | { kind: "save"; dir: string; name_template: string };

/** A step type that this version does not know, such as one from a newer file. */
export class UnknownNodeKind extends Error {
  readonly kind: string;

  constructor(kind: string) {
    super(kind);
    this.name = "UnknownNodeKind";
    this.kind = kind;
  }
}

export interface NodeKindMeta {
  key: NodeKindKey;
  label: string;
  labelKey?: string;
  category: "input" | "modify" | "convert" | "output";
  /** Only an old preset has it: it opens, and the list of steps skips it. */
  retired?: true;
  defaultPayload: () => NodeKindPayload;
  summary: (payload: NodeKindPayload, t: TFunction) => string;
}

// The two name tables are built at each draw, so a change of the language
// changes a summary at once.
function presetNames(t: TFunction): Record<CompressOptionsValue["preset"], string> {
  return {
    recommended: t("tools:compress.preset_recommended"),
    high: t("tools:compress.preset_high"),
    maximum: t("tools:compress.preset_maximum"),
    custom: t("tools:compress.preset_custom"),
  };
}

function ocrOutputNames(t: TFunction): Record<OcrOptionsValue["output"], string> {
  return {
    searchable_pdf: t("common:ocr_options.output_searchable"),
    pdf_plus_text: t("common:ocr_options.output_pdf_text"),
    text_only: t("common:ocr_options.output_text"),
  };
}

/** The words of a line that are there. An empty field leaves no sign behind. */
const filled = (words: string[], sign: string) => words.filter(Boolean).join(sign);

const noPages = (t: TFunction) => t("pipeline:node_summary.page_count", { count: 0 });

export const NODE_KINDS: NodeKindMeta[] = [
  {
    key: "open_file",
    label: "Open file",
    labelKey: "nodes.open_file",
    category: "input",
    defaultPayload: () => ({ kind: "open_file", paths: [] }),
    summary: (p) =>
      p.kind === "open_file" ? (p.paths.length === 0 ? "" : `${p.paths.length} PDF`) : "",
  },
  {
    key: "merge",
    label: "Merge",
    category: "input",
    defaultPayload: () => ({ kind: "merge" }),
    summary: (_p, t) => t("pipeline:node_summary.merge"),
  },
  {
    key: "convert_import",
    label: "Convert (to PDF)",
    category: "input",
    defaultPayload: () => ({
      kind: "convert_import",
      extra_inputs: [],
      page: DEFAULT_CONVERT_IMPORT_OPTIONS,
    }),
    summary: (_p, t) => t("pipeline:node_summary.convert_import"),
  },
  {
    key: "compress",
    label: "Compress",
    category: "modify",
    defaultPayload: () => ({
      kind: "compress",
      options: DEFAULT_COMPRESS_OPTIONS,
    }),
    summary: (p, t) =>
      p.kind === "compress" ? presetNames(t)[p.options.preset] : "",
  },
  {
    key: "optimize",
    label: "Optimize",
    category: "modify",
    defaultPayload: () => ({
      kind: "optimize",
      options: DEFAULT_OPTIMIZE_OPTIONS,
    }),
    summary: (p, t) =>
      p.kind === "optimize"
        ? [
            p.options.linearize && t("pipeline:node_summary.linearize"),
            p.options.subset_fonts && t("pipeline:node_summary.subset"),
            p.options.object_streams && t("pipeline:node_summary.object_streams"),
            p.options.convert_pdfa !== null && `PDF/A-${p.options.convert_pdfa}b`,
          ]
            .filter(Boolean)
            .join(", ") || t("pipeline:node_summary.no_options")
        : "",
  },
  {
    key: "unlock",
    label: "Unlock",
    category: "modify",
    defaultPayload: () => ({
      kind: "unlock",
      options: DEFAULT_UNLOCK_OPTIONS,
    }),
    summary: (p, t) => {
      if (p.kind !== "unlock") return "";
      return p.options.password ? t("pipeline:node_summary.password_set") : t("pipeline:node_summary.no_password");
    },
  },
  {
    key: "split",
    label: "Split",
    category: "modify",
    defaultPayload: () => ({
      kind: "split",
      options: DEFAULT_SPLIT_OPTIONS,
    }),
    summary: (p, t) =>
      p.kind === "split" ? t("pipeline:node_summary.ranges", { count: p.options.ranges.length }) : "",
  },
  {
    key: "extract",
    label: "Extract",
    category: "modify",
    defaultPayload: () => ({
      kind: "extract",
      options: DEFAULT_EXTRACT_OPTIONS,
    }),
    summary: (p, t) => {
      if (p.kind !== "extract") return "";
      const pages = p.options.pageInput.trim();
      return pages ? t("pipeline:node_summary.pages", { pages }) : noPages(t);
    },
  },
  {
    key: "crop",
    label: "Crop",
    category: "modify",
    defaultPayload: () => ({ kind: "crop", options: DEFAULT_CROP_OPTIONS }),
    summary: (p, t) => {
      if (p.kind !== "crop") return "";
      const { auto_detect, bbox } = p.options;
      if (auto_detect) return t("pipeline:node_summary.auto_detect");
      if (!bbox) return t("pipeline:node_summary.no_crop_box");
      return t("pipeline:node_summary.crop_box", { box: bbox.map((n) => n.toFixed(0)).join(", ") });
    },
  },
  {
    key: "organize_rotate",
    label: "Rotate pages",
    category: "modify",
    defaultPayload: () => ({ kind: "organize_rotate", rotations: [] }),
    summary: (p, t) =>
      p.kind === "organize_rotate" ? t("pipeline:node_summary.rotations", { count: p.rotations.length }) : "",
  },
  {
    key: "organize_delete",
    label: "Delete pages",
    category: "modify",
    defaultPayload: () => ({ kind: "organize_delete", pages: [] }),
    summary: (p, t) =>
      p.kind === "organize_delete" ? t("pipeline:node_summary.page_count", { count: p.pages.length }) : "",
  },
  {
    key: "organize_reorder",
    label: "Reorder pages",
    category: "modify",
    defaultPayload: () => ({ kind: "organize_reorder", new_order: [] }),
    summary: (p, t) => {
      if (p.kind !== "organize_reorder") return "";
      if (p.new_order.length === 0) return noPages(t);
      const order = p.new_order.slice(0, 5).join(", ") + (p.new_order.length > 5 ? ", ..." : "");
      return t("pipeline:node_summary.order", { order });
    },
  },
  {
    key: "organize_insert_blank",
    label: "Insert blank page",
    category: "modify",
    defaultPayload: () => ({
      kind: "organize_insert_blank",
      after_page_index: 0,
      width: 612,
      height: 792,
    }),
    summary: (p, t) =>
      p.kind === "organize_insert_blank"
        ? t("pipeline:node_summary.after_page", {
            page: p.after_page_index + 1,
            width: p.width.toFixed(0),
            height: p.height.toFixed(0),
          })
        : "",
  },
  {
    key: "ocr",
    label: "OCR",
    category: "modify",
    defaultPayload: () => ({
      kind: "ocr",
      options: { ...DEFAULT_OCR_OPTIONS, language: newOcrLanguage() },
    }),
    summary: (p, t) =>
      p.kind === "ocr"
        ? `${filled([p.options.language, `${p.options.dpi} DPI`], " @ ")} (${ocrOutputNames(t)[p.options.output]})`
        : "",
  },
  {
    key: "convert",
    label: "Convert (export)",
    category: "convert",
    defaultPayload: () => ({
      kind: "convert",
      options: DEFAULT_CONVERT_EXPORT_OPTIONS,
    }),
    summary: (p) => (p.kind === "convert" ? `-> ${p.options.format}` : ""),
  },
  {
    key: "stamp",
    label: "Stamp",
    category: "modify",
    defaultPayload: () => ({ kind: "stamp", options: DEFAULT_STAMP_OPTIONS }),
    summary: (p, t) => (p.kind === "stamp" ? stampSummary(p.options, t) : ""),
  },
  {
    key: "watermark",
    label: "Watermark",
    category: "modify",
    retired: true,
    defaultPayload: () => ({ kind: "watermark", text: "DRAFT", opacity: 0.4 }),
    summary: (p, t) => {
      if (p.kind !== "watermark") return "";
      return p.text ? t("pipeline:node_summary.does_not_run", { text: p.text }) : t("errors:pipeline_watermark");
    },
  },
  {
    key: "save",
    label: "Save",
    category: "output",
    defaultPayload: () => ({
      kind: "save",
      dir: "",
      name_template: "{stem}_processed.pdf",
    }),
    summary: (p, t) => {
      if (p.kind !== "save") return "";
      return p.dir ? filled([p.dir, p.name_template], " / ") : t("pipeline:node_summary.no_folder");
    },
  },
];

export function nodeKindByKey(key: NodeKindKey): NodeKindMeta {
  const m = NODE_KINDS.find((k) => k.key === key);
  if (!m) throw new UnknownNodeKind(key);
  return m;
}

/**
 * Serialise a payload from the editor's shape into the Rust DAG's shape.
 * The Rust side uses snake_case keys and the `type` tag on each variant
 * (see `pipeline::dag::NodeKind`).
 */
export function payloadToRust(payload: NodeKindPayload): NodeKind {
  switch (payload.kind) {
    case "open_file":
      return {
        type: "open_file",
        paths: payload.paths,
      };
    case "compress":
      return { type: "compress", options: payload.options };
    case "optimize":
      return { type: "optimize", options: payload.options };
    case "unlock":
      return {
        type: "unlock",
        password: payload.options.password || null,
      };
    case "convert":
      return { type: "convert", options: toExportOptions(payload.options), out_dir: payload.out_dir ?? null };
    case "convert_import":
      return {
        type: "convert_import",
        extra_inputs: payload.extra_inputs,
        page: payload.page,
      };
    case "merge":
      return { type: "merge" };
    case "split":
      return {
        type: "split",
        ranges: payload.options.ranges.map((r): [number, number] => [r.from, r.to]),
      };
    case "extract":
      // A wrong text gives no page, and the run stops with a message.
      return { type: "extract", pages: readPageList(payload.options.pageInput).pages ?? [] };
    case "organize_rotate":
      return { type: "organize_rotate", rotations: payload.rotations };
    case "organize_delete":
      return { type: "organize_delete", pages: payload.pages };
    case "organize_reorder":
      return { type: "organize_reorder", new_order: payload.new_order };
    case "organize_insert_blank":
      return {
        type: "organize_insert_blank",
        after_page_index: payload.after_page_index,
        width: payload.width,
        height: payload.height,
      };
    case "crop":
      return { type: "crop", options: toCropOptions(payload.options) };
    case "ocr":
      return { type: "ocr", ...payload.options };
    case "stamp":
      return { type: "stamp", options: payload.options };
    case "watermark":
      return {
        type: "watermark",
        text: payload.text,
        opacity: payload.opacity,
      };
    case "save":
      return {
        type: "save",
        dir: payload.dir,
        name_template: payload.name_template,
      };
    default:
      // A saved preset can hold a kind that this version does not know.
      throw new UnknownNodeKind((payload as { kind: string }).kind);
  }
}
