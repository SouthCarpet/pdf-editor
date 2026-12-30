// A saved Pipeline preset holds the options in the shape of the version that
// saved it. Version 1.1.0 also saved options that never had an effect; they are
// dropped with no message.
import {
  DEFAULT_COMPRESS_OPTIONS,
  DEFAULT_CONVERT_EXPORT_OPTIONS,
  DEFAULT_CONVERT_IMPORT_OPTIONS,
  DEFAULT_CROP_OPTIONS,
  DEFAULT_OCR_OPTIONS,
  DEFAULT_OPTIMIZE_OPTIONS,
  METADATA_FIELDS,
  type ConvertExportOptionsValue,
} from "@/components/tools/options/defaults";
import { ALL_PAGES, readPageList } from "@/lib/pageList";
import type { MetadataField } from "@/bindings";
import { DEFAULT_STAMP_OPTIONS, type NodeKindPayload } from "./nodeKinds";

type Saved = Record<string, unknown>;

/** The saved value of each option of today, else its default. */
function known<T extends object>(defaults: T, saved: Saved): T {
  const values = Object.entries(defaults).map(([name, value]) => [name, saved[name] ?? value]);
  return Object.fromEntries(values) as T;
}

/** 1.1.0 saved the choices of "custom" and did not follow them. The user set
 * them, so they count from now on. Black and white is gone: the colours stay. */
function compressOptions(saved: Saved) {
  if (!("customQuality" in saved)) return known(DEFAULT_COMPRESS_OPTIONS, saved);
  return known(DEFAULT_COMPRESS_OPTIONS, {
    preset: saved.preset,
    quality: saved.customQuality,
    dpi: saved.colorDpi,
    grey: saved.colorMode === "grayscale",
  });
}

/** The names of the versions of PDF/A in the list of 1.1.0: 1b, 2b, 2u and 3b. */
const PDFA_VERSIONS_1_1: Record<number, number> = { 1: 1, 2: 2, 3: 2, 4: 3 };

/** 1.1.0 saved a box for the metadata and one for each field. It
 * removed them all, and it did not follow the boxes. The user set them, so they
 * count from now on. */
function metadataFields(saved: Saved): MetadataField[] {
  if (saved.strip_metadata !== true) return [];
  const boxes = (saved.strip_metadata_fields ?? {}) as Partial<Record<MetadataField, boolean>>;
  return METADATA_FIELDS.filter((field) => boxes[field] !== false);
}

function optimizeOptions(saved: Saved) {
  const options = known(DEFAULT_OPTIMIZE_OPTIONS, saved);
  if (!("pdfa" in saved)) return options;
  return {
    ...options,
    remove_metadata: metadataFields(saved),
    ocr_language: saved.ocr === true ? String(saved.ocr_lang ?? "eng") : null,
    convert_pdfa: saved.pdfa === true ? (PDFA_VERSIONS_1_1[Number(saved.pdfa_version)] ?? 2) : null,
  };
}

/** 1.1.0 showed these choices for an export and did not follow them. The user
 * set them, so they count from now on. The quality 85 was the first value of
 * the form, and each JPG had the quality 90. */
function exportOptions(saved: Saved): ConvertExportOptionsValue {
  if (!("rasterDpi" in saved)) return known(DEFAULT_CONVERT_EXPORT_OPTIONS, saved);
  const text = String(saved.pageRange);
  const isList = readPageList(text).pages !== null;
  return known(DEFAULT_CONVERT_EXPORT_OPTIONS, {
    format: saved.format,
    pages: isList ? { which: "range", text } : ALL_PAGES,
    dpi: saved.rasterDpi,
    grey: saved.rasterColorMode === "grayscale",
    jpeg_quality: saved.jpegQuality === 85 ? 90 : saved.jpegQuality,
    pdfa_version: saved.pdfaVersion,
  });
}

/** 1.1.0 cropped all pages or the page of the automatic detection (from 0). */
function cropOptions(saved: Saved) {
  const options = known(DEFAULT_CROP_OPTIONS, saved);
  if (saved.apply_to_all_pages !== false) return options;
  return { ...options, pages: { which: "range" as const, text: String(options.page_index + 1) } };
}

/** The step `config` of a saved preset, as this version reads it. A kind that
 * this version does not know stays as it is, so its error names it. */
export function savedConfig(config: unknown): NodeKindPayload {
  const step = config as { kind: NodeKindPayload["kind"]; options?: Saved } & Saved;
  // 1.1.0 kept the options of Crop and OCR in the step itself.
  const options = step.options ?? step;
  switch (step.kind) {
    case "compress":
      return { kind: step.kind, options: compressOptions(options) };
    case "optimize":
      return { kind: step.kind, options: optimizeOptions(options) };
    case "convert":
      return { ...step, kind: step.kind, options: exportOptions(options) };
    case "convert_import":
      // 1.1.0 saved a page size that it neither showed nor used.
      return { ...step, page: step.page ?? DEFAULT_CONVERT_IMPORT_OPTIONS } as NodeKindPayload;
    case "crop":
      return { kind: step.kind, options: cropOptions(options) };
    case "ocr":
      return { kind: step.kind, options: known(DEFAULT_OCR_OPTIONS, options) };
    case "stamp":
      return { kind: step.kind, options: known(DEFAULT_STAMP_OPTIONS, options) };
    default:
      return config as NodeKindPayload;
  }
}
