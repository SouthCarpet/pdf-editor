// Plan 177 A6, controller call 28: a preset of version 1.1.0 opens as before,
// also with every option that is gone, and it keeps its other values. The JSON
// is what the editor of 1.1.0 wrote for each step (`payload` and its options).
import { describe, expect, it } from "vitest";
import { NODE_KINDS, payloadToRust } from "../nodeKinds";
import { savedConfig } from "../savedSteps";
import preset from "./preset-1.1.0.json";

const step = (id: string) => {
  const config = preset.nodes.find((node) => node.id === id)?.config;
  return payloadToRust(savedConfig(config));
};

describe("a preset of version 1.1.0", () => {
  it("has each kind of step of that version", () => {
    const kinds = preset.nodes.map((node) => node.kind).sort();
    const newer = ["stamp"];
    const older = NODE_KINDS.map((kind) => kind.key).filter((key) => !newer.includes(key));
    expect(kinds).toEqual(older.sort());
  });

  // The user set these values, so the step follows them from now on.
  it("follows the quality, the resolution and the colours of a custom Compress step", () => {
    expect(step("compress")).toEqual({
      type: "compress",
      options: { preset: "custom", quality: 40, dpi: 96, grey: true },
    });
  });

  it("keeps the colours of a Compress step that asked for black and white", () => {
    const saved = { preset: "custom", customQuality: 70, colorDpi: 100, colorMode: "monochrome" };
    expect(payloadToRust(savedConfig({ kind: "compress", options: saved }))).toEqual({
      type: "compress",
      options: { preset: "custom", quality: 70, dpi: 100, grey: false },
    });
  });

  it("keeps the choices of Optimize that do something", () => {
    expect(step("optimize")).toEqual({
      type: "optimize",
      options: {
        linearize: false,
        remove_unused: true,
        subset_fonts: false,
        object_streams: true,
        // The box of the title was not ticked, so the title stays.
        remove_metadata: [
          "author",
          "subject",
          "keywords",
          "creator",
          "producer",
          "creation_date",
          "mod_date",
        ],
        ocr_language: "slk",
        flatten_annotations: true,
        flatten_include_forms: true,
        remove_form_data: false,
        convert_pdfa: 3,
      },
    });
  });

  // The user set these values, so the step follows them from now on.
  it("follows the pages and the picture options of an export", () => {
    expect(step("convert")).toEqual({
      type: "convert",
      options: {
        format: "jpg",
        pages: { list: [2, 3] },
        dpi: 300,
        grey: true,
        jpeg_quality: 50,
        pdfa_version: 3,
      },
      out_dir: null,
    });
  });

  // The values that the form of 1.1.0 showed first, and the result of 1.1.0:
  // all pages in colour at 150 dpi, each JPG with quality 90.
  it.each(["all", "", "current", "x"])("exports as before with the page text %j", (pageRange) => {
    const saved = {
      format: "jpg", rasterDpi: 150, rasterColorMode: "rgb", jpegQuality: 85, pageRange,
      pdfaVersion: 2,
    };
    expect(payloadToRust(savedConfig({ kind: "convert", options: saved }))).toMatchObject({
      options: { pages: "all", dpi: 150, grey: false, jpeg_quality: 90, pdfa_version: 2 },
    });
  });

  // 1.1.0 saved "a4" and "10mm" and showed neither, so the page stays as large
  // as the picture.
  it("imports a picture on a page of its own size", () => {
    const page = { size: "picture", margin_mm: 0, orientation: "auto", width_mm: 210, height_mm: 297 };
    const saved = { kind: "convert_import", extra_inputs: [], options: { pageSize: "a4", margins: "10mm" } };
    expect(payloadToRust(savedConfig(saved))).toEqual({ type: "convert_import", extra_inputs: [], page });
    expect(step("import")).toEqual({
      type: "convert_import",
      extra_inputs: ["C:\\docs\\photo.png"],
      page,
    });
  });

  it("keeps the box and the page of a crop", () => {
    expect(step("crop")).toEqual({
      type: "crop",
      options: {
        bbox: [10, 20, 300, 400],
        auto_detect: false,
        auto_detect_threshold: 200,
        page_index: 2,
        pages: { list: [3] },
      },
    });
  });

  it("keeps the engine, the language and the files of an OCR step", () => {
    expect(step("ocr")).toEqual({
      type: "ocr",
      engine: "rapidocr",
      language: "slk",
      dpi: 400,
      output: "pdf_plus_text",
    });
  });

  it.each([
    ["open", { type: "open_file", paths: ["C:\\docs\\one.pdf"] }],
    ["unlock", { type: "unlock", password: "abc" }],
    ["merge", { type: "merge" }],
    ["split", { type: "split", ranges: [[1, 2], [5, 5]] }],
    ["extract", { type: "extract", pages: [1, 3, 4] }],
    ["rotate", { type: "organize_rotate", rotations: [[2, 90]] }],
    ["delete", { type: "organize_delete", pages: [3] }],
    ["reorder", { type: "organize_reorder", new_order: [2, 1] }],
    ["blank", { type: "organize_insert_blank", after_page_index: 1, width: 595, height: 842 }],
    ["watermark", { type: "watermark", text: "COPY", opacity: 0.3 }],
    ["save", { type: "save", dir: "C:\\out", name_template: "{stem}_done.pdf" }],
  ])("keeps the values of the step %s", (id, expected) => {
    expect(step(id)).toEqual(expected);
  });

  it.each([1, 2, 3, 4])("reads version %i of PDF/A by the name that the list showed", (version) => {
    const shown: Record<number, number> = { 1: 1, 2: 2, 3: 2, 4: 3 };
    const saved = { kind: "optimize", options: { pdfa: true, pdfa_version: version } };
    expect(payloadToRust(savedConfig(saved))).toMatchObject({
      options: { convert_pdfa: shown[version] },
    });
  });
});

describe("a preset of this version", () => {
  it.each(NODE_KINDS.map((kind) => [kind.key, kind.defaultPayload()] as const))(
    "opens the step %s with the values that were saved",
    (_key, payload) => {
      const saved: unknown = JSON.parse(JSON.stringify(payload));
      expect(savedConfig(saved)).toEqual(payload);
    },
  );
});
