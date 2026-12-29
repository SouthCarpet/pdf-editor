// The default value of each options form. A form with a type from the bindings
// sends its value to Rust as it is, so a field with no effect has no place here:
// `src-tauri/src/commands/option_effect_tests.rs` names the proof of each field.
import type {
  CompressOptions,
  CropOptions,
  ExportOptions,
  MetadataField,
  ImportPage,
  OcrEngine,
  OcrOutputMode,
  OptimizeOptions,
} from "@/bindings";
import { ALL_PAGES, missingPage, toPageChoice, type PageChoiceValue } from "@/lib/pageList";

// ----- Compress -----

export type CompressOptionsValue = CompressOptions;

export const DEFAULT_COMPRESS_OPTIONS: CompressOptionsValue = {
  preset: "recommended",
  quality: 85,
  dpi: 150,
  grey: false,
};

// ----- Optimize -----

export type OptimizeOptionsValue = OptimizeOptions;

/** The fields of the document information, in the order of the form. */
export const METADATA_FIELDS = [
  "title",
  "author",
  "subject",
  "keywords",
  "creator",
  "producer",
  "creation_date",
  "mod_date",
] as const satisfies readonly MetadataField[];

export const DEFAULT_OPTIMIZE_OPTIONS: OptimizeOptionsValue = {
  linearize: true,
  remove_unused: true,
  subset_fonts: true,
  object_streams: true,
  remove_metadata: [],
  flatten_annotations: false,
  flatten_include_forms: false,
  remove_form_data: false,
  ocr_language: null,
  convert_pdfa: null,
};

// ----- Unlock -----

export interface UnlockOptionsValue {
  password: string;
}

export const DEFAULT_UNLOCK_OPTIONS: UnlockOptionsValue = {
  password: "",
};

// ----- Convert Export -----

export interface ConvertExportOptionsValue extends Omit<ExportOptions, "pages"> {
  pages: PageChoiceValue;
}

export const DEFAULT_CONVERT_EXPORT_OPTIONS: ConvertExportOptionsValue = {
  format: "png",
  pages: ALL_PAGES,
  dpi: 150,
  grey: false,
  jpeg_quality: 90,
  pdfa_version: 2,
};

/** The value for Rust, for the tool page and for the step of the Pipeline. */
export function toExportOptions(value: ConvertExportOptionsValue): ExportOptions {
  return { ...value, pages: toPageChoice(value.pages) };
}

// ----- Convert Import -----

/** A number of Rust can be null in the bindings; the form always has one. */
export type ConvertImportOptionsValue = {
  [Field in keyof ImportPage]: NonNullable<ImportPage[Field]>;
};

export const DEFAULT_CONVERT_IMPORT_OPTIONS: ConvertImportOptionsValue = {
  size: "picture",
  width_mm: 210,
  height_mm: 297,
  orientation: "auto",
  margin_mm: 0,
};

/** The sides of a page of the user, in millimetres. */
export const OWN_SIDE_MM = { from: 10, to: 5080 };

/** The shortest side of each page size, in millimetres. */
function shortestSide(page: ConvertImportOptionsValue): number {
  const fixed = { picture: OWN_SIDE_MM.to, a4: 210, letter: 215.9, legal: 215.9 };
  return page.size === "own" ? Math.min(page.width_mm, page.height_mm) : fixed[page.size];
}

/** What is wrong with the page around a picture. Rust has the same rule
 * (`ImportPage::check`). */
export function importPageProblem(page: ConvertImportOptionsValue): "size" | "margins" | null {
  const isSide = (side: number) => side >= OWN_SIDE_MM.from && side <= OWN_SIDE_MM.to;
  if (page.size === "own" && !(isSide(page.width_mm) && isSide(page.height_mm))) return "size";
  const space = shortestSide(page) - 2 * page.margin_mm;
  return page.margin_mm >= 0 && space >= 1 ? null : "margins";
}

const PICTURES = ["png", "jpg", "jpeg", "tif", "tiff", "bmp"];

/** True when the app puts the file on a page by itself. A document has pages
 * of its own. */
export function isPicture(path: string): boolean {
  return PICTURES.some((extension) => path.toLowerCase().endsWith(`.${extension}`));
}

// ----- Split -----

export interface SplitOptionsValue {
  ranges: Array<{ from: number; to: number }>;
}

export const DEFAULT_SPLIT_OPTIONS: SplitOptionsValue = {
  ranges: [{ from: 1, to: 1 }],
};

/** The first page of the ranges that the document does not have. */
export function missingRangePage(value: SplitOptionsValue, total?: number): number | undefined {
  return missingPage(value.ranges.flatMap(({ from, to }) => [from, to]), total);
}

// ----- Extract -----

export interface ExtractOptionsValue {
  pageInput: string;
}

export const DEFAULT_EXTRACT_OPTIONS: ExtractOptionsValue = {
  pageInput: "1",
};

// ----- Crop -----

export interface CropOptionsValue extends Omit<CropOptions, "pages"> {
  pages: PageChoiceValue;
  bbox: [number, number, number, number] | null;
}

export const DEFAULT_CROP_OPTIONS: CropOptionsValue = {
  bbox: null,
  auto_detect: true,
  auto_detect_threshold: 240,
  page_index: 0,
  pages: ALL_PAGES,
};

/** The value for Rust, for the Crop panel and for the step of the Pipeline. */
export function toCropOptions(value: CropOptionsValue): CropOptions {
  return { ...value, pages: toPageChoice(value.pages) };
}

// ----- OCR -----

export interface OcrOptionsValue {
  engine: OcrEngine;
  language: string;
  dpi: number;
  output: OcrOutputMode;
}

export const DEFAULT_OCR_OPTIONS: OcrOptionsValue = {
  engine: "tesseract",
  language: "eng",
  dpi: 300,
  output: "searchable_pdf",
};

// ----- Organize -----

export interface RotateOptionsValue {
  rotations: Array<[number, number]>;
}

export const DEFAULT_ROTATE_OPTIONS: RotateOptionsValue = { rotations: [] };

export interface DeletePagesOptionsValue {
  pages: number[];
}

export const DEFAULT_DELETE_PAGES_OPTIONS: DeletePagesOptionsValue = {
  pages: [],
};

export interface ReorderOptionsValue {
  new_order: number[];
}

export const DEFAULT_REORDER_OPTIONS: ReorderOptionsValue = { new_order: [] };

export interface InsertBlankOptionsValue {
  after_page_index: number;
  width: number;
  height: number;
}

export const DEFAULT_INSERT_BLANK_OPTIONS: InsertBlankOptionsValue = {
  after_page_index: 0,
  width: 612,
  height: 792,
};

// ----- Annotate -----

export type AnnotateMode =
  | "highlight"
  | "freetext"
  | "square"
  | "strikethrough"
  | "underline"
  | "ink";

export interface AnnotateOptionsValue {
  mode: AnnotateMode;
  annotations_json: string;
  color: string;
  opacity: number;
  stroke_width: number;
}

export const DEFAULT_ANNOTATE_OPTIONS: AnnotateOptionsValue = {
  mode: "highlight",
  annotations_json: "[]",
  color: "#FFFF00",
  opacity: 0.5,
  stroke_width: 2,
};

// ----- Watermark -----

export type WatermarkMode = "text" | "image";
export type WatermarkPosition =
  | "top_left"
  | "top_center"
  | "top_right"
  | "middle_left"
  | "center"
  | "middle_right"
  | "bottom_left"
  | "bottom_center"
  | "bottom_right";

export interface WatermarkOptionsValue {
  watermark_mode: WatermarkMode;
  text: string;
  image_path: string | null;
  font_family: string;
  font_size: number;
  color: string;
  opacity: number;
  rotation: number;
  position: WatermarkPosition;
  page_range: string;
  behind_text: boolean;
}

export const DEFAULT_WATERMARK_OPTIONS: WatermarkOptionsValue = {
  watermark_mode: "text",
  text: "DRAFT",
  image_path: null,
  font_family: "Arial",
  font_size: 48,
  color: "#888888",
  opacity: 0.4,
  rotation: -45,
  position: "center",
  page_range: "all",
  behind_text: false,
};

// ----- Compare -----

export type CompareMode = "visual" | "text";

export interface CompareOptionsValue {
  mode: CompareMode;
  visualDpi: number;
  visualTolerancePercent: number;
}

export const DEFAULT_COMPARE_OPTIONS: CompareOptionsValue = {
  mode: "visual",
  visualDpi: 150,
  visualTolerancePercent: 3,
};
