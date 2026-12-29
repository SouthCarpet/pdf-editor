// Plan 177 A6, controller call 9. A job finds its events and its Cancel only
// when the page sends the id under the name that Rust reads (`job_id`). Six
// pages sent `jobId`, `outDir` and `removeUnused`, and Rust has no such fields.
// Oracle: the `*Args` types in `src/bindings.ts`, which come from Rust.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ReactElement } from "react";
import i18n from "@/i18n";
import { useJobsStore } from "@/stores/jobsStore";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { ConvertTool } from "../ConvertTool";
import { ExtractTool } from "../ExtractTool";
import { MergeTool } from "../MergeTool";
import { OptimizeTool } from "../OptimizeTool";
import { SplitTool } from "../SplitTool";

const sent = vi.hoisted(() => vi.fn());
/** The search of the address: the direction of Convert. */
const search = vi.hoisted(() => ({ direction: "export" }));

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

vi.mock("@tanstack/react-router", () => ({ useNavigate: () => vi.fn(), useSearch: () => search }));

// Every command answers "ok" and says its name and its argument.
vi.mock("@/bindings", () => ({
  commands: new Proxy(
    {},
    {
      get: (_target, name) => async (args: unknown) => {
        if (name === "signedFileIsKept") return { status: "ok", data: false };
        if (name === "pageCountCmd") return { status: "ok", data: 5 };
        if (name === "listOcrBackends") return [];
        sent(name, args);
        return { status: "ok", data: { output_paths: ["C:\\out\\out.pdf"] } };
      },
    },
  ),
}));

const INPUT = "C:\\in\\a.pdf";
const PHOTO = "C:\\in\\a.png";
const OUT = "C:\\out\\out.pdf";
const DIR = "C:\\out";

const optimize = {
  linearize: expect.any(Boolean),
  remove_unused: expect.any(Boolean),
  subset_fonts: expect.any(Boolean),
  object_streams: expect.any(Boolean),
  remove_metadata: expect.any(Array),
  ocr_language: null,
  flatten_annotations: expect.any(Boolean),
  flatten_include_forms: expect.any(Boolean),
  remove_form_data: expect.any(Boolean),
  convert_pdfa: null,
};

const PAGES: [string, ReactElement, string, Record<string, unknown>][] = [
  ["tools:merge.run", <MergeTool />, "mergePdfsCmd", { inputs: [INPUT, INPUT], output: OUT }],
  ["tools:split.run", <SplitTool />, "splitPdfCmd", { input: INPUT, ranges: [[1, 1]], out_dir: DIR }],
  ["tools:extract.run", <ExtractTool />, "extractPagesCmd", { input: INPUT, pages: [1], output: OUT }],
  ["tools:optimize.run", <OptimizeTool />, "optimizePdfCmd", { input: INPUT, output: OUT, options: optimize }],
  [
    "tools:convert.run",
    <ConvertTool />,
    "convertPdfExportCmd",
    {
      input: INPUT,
      options: {
        format: "png",
        pages: "all",
        dpi: 150,
        grey: false,
        jpeg_quality: 90,
        pdfa_version: 2,
      },
      out_dir: DIR,
    },
  ],
  [
    "tools:convert.run",
    <ConvertTool />,
    "convertToPdfCmd",
    {
      inputs: [PHOTO, PHOTO],
      output: OUT,
      page: { size: "picture", width_mm: 210, height_mm: 297, orientation: "auto", margin_mm: 0 },
    },
  ],
];

describe("the tool pages", () => {
  beforeEach(() => {
    resetFakeBridge();
    sent.mockReset();
    useJobsStore.setState({ jobs: new Map() });
    fakeBridge.pickSavePath.mockResolvedValue(OUT);
  });

  it.each(PAGES)("%s sends the fields that Rust reads", async (run, page, command, args) => {
    search.direction = command === "convertToPdfCmd" ? "import" : "export";
    render(page);
    const files = (args.inputs ?? [args.input]) as string[];
    fakeBridge.pickPaths.mockResolvedValue(files);
    fireEvent.click(screen.getByRole("button", { name: i18n.t("open") }));
    await screen.findAllByTitle(files[0]);
    fakeBridge.pickPaths.mockResolvedValue([DIR]);
    for (const field of screen.queryAllByRole("textbox")) {
      if ((field as HTMLInputElement).value === "") fireEvent.change(field, { target: { value: "1" } });
    }

    fireEvent.click(screen.getByRole("button", { name: i18n.t(run) }));

    await waitFor(() => {
      expect(Array.from(useJobsStore.getState().jobs.values())[0]?.status).toBe("done");
    });
    const [id] = useJobsStore.getState().jobs.keys();
    expect(sent).toHaveBeenCalledExactlyOnceWith(command, { ...args, job_id: id });
  });
});

// Plan 177 A6, controller call 28: a page that the file does not have stops
// before any work, with a message beside the field. The file has five pages.
describe("the pages of a file", () => {
  const open = async (page: ReactElement) => {
    render(page);
    fakeBridge.pickPaths.mockResolvedValue([INPUT]);
    fireEvent.click(screen.getByRole("button", { name: i18n.t("open") }));
    await screen.findByTitle(INPUT);
  };
  const type = (field: HTMLElement, value: string) =>
    fireEvent.change(field, { target: { value } });
  const runButton = (key: string) => screen.getByRole("button", { name: i18n.t(key) });

  beforeEach(() => {
    search.direction = "export";
    resetFakeBridge();
    sent.mockReset();
    useJobsStore.setState({ jobs: new Map() });
  });

  it("go to an export as a list", async () => {
    await open(<ConvertTool />);
    type(screen.getByLabelText(i18n.t("tools:pages.label")), "range");
    type(screen.getByLabelText(i18n.t("tools:pages.numbers")), "1-3, 5");
    fakeBridge.pickPaths.mockResolvedValue([DIR]);

    fireEvent.click(runButton("tools:convert.run"));

    await waitFor(() => expect(sent).toHaveBeenCalledOnce());
    expect(sent.mock.calls[0][1]).toMatchObject({ options: { pages: { list: [1, 2, 3, 5] } } });
  });

  it.each([
    ["9", "tools:pages.missing", { page: 9 }],
    ["two", "tools:pages.wrong", {}],
    ["", "tools:pages.empty", {}],
  ])("that cannot be exported (%j) get a message beside the field", async (text, key, values) => {
    await open(<ConvertTool />);
    type(screen.getByLabelText(i18n.t("tools:pages.label")), "range");
    const field = screen.getByLabelText(i18n.t("tools:pages.numbers"));
    type(field, "1");
    type(field, text);

    await waitFor(() => expect(field).toHaveAccessibleDescription(i18n.t(key, values)));
    expect(runButton("tools:convert.run")).toBeDisabled();
  });

  it("stop Extract for a page that the file does not have", async () => {
    await open(<ExtractTool />);
    const field = screen.getByLabelText(i18n.t("tools:pages.numbers"));
    type(field, "4-6");

    await waitFor(() =>
      expect(field).toHaveAccessibleDescription(i18n.t("tools:pages.missing", { page: 6 })),
    );
    expect(runButton("tools:extract.run")).toBeDisabled();
  });

  it("stop Split for a page that the file does not have", async () => {
    await open(<SplitTool />);
    type(screen.getByLabelText(i18n.t("split_options.range_end_aria", { index: 1 })), "6");

    await screen.findByText(i18n.t("tools:pages.missing", { page: 6 }));
    expect(runButton("tools:split.run")).toBeDisabled();
  });
});

describe("the page around an imported picture", () => {
  const add = async (path: string) => {
    fakeBridge.pickPaths.mockResolvedValue([path]);
    fireEvent.click(screen.getByRole("button", { name: i18n.t("open") }));
    await screen.findByTitle(path);
  };
  const type = (key: string, value: string) =>
    fireEvent.change(screen.getByLabelText(i18n.t(key)), { target: { value } });

  beforeEach(() => {
    search.direction = "import";
    resetFakeBridge();
    sent.mockReset();
    useJobsStore.setState({ jobs: new Map() });
    fakeBridge.pickSavePath.mockResolvedValue(OUT);
  });

  it("goes to the import", async () => {
    render(<ConvertTool />);
    await add("C:\\in\\a.JPG");
    type("tools:convert_import.page_size", "a4");
    type("tools:convert_import.orientation", "landscape");
    type("tools:convert_import.margins", "15");

    fireEvent.click(screen.getByRole("button", { name: i18n.t("tools:convert.run") }));

    await waitFor(() => expect(sent).toHaveBeenCalledOnce());
    expect(sent.mock.calls[0][1]).toMatchObject({
      page: { size: "a4", orientation: "landscape", margin_mm: 15 },
    });
  });

  it("is no choice for a document, also next to a picture", async () => {
    render(<ConvertTool />);
    expect(screen.queryByLabelText(i18n.t("tools:convert_import.page_size"))).toBeNull();
    await add("C:\\in\\a.png");
    expect(screen.getByLabelText(i18n.t("tools:convert_import.page_size"))).toBeInTheDocument();
    await add("C:\\in\\letter.docx");
    expect(screen.queryByLabelText(i18n.t("tools:convert_import.page_size"))).toBeNull();
  });

  it("refuses margins that leave no space, beside the field", async () => {
    render(<ConvertTool />);
    await add("C:\\in\\a.png");
    type("tools:convert_import.page_size", "a4");
    type("tools:convert_import.margins", "105");

    expect(screen.getByLabelText(i18n.t("tools:convert_import.margins"))).toHaveAccessibleDescription(
      i18n.t("tools:convert_import.margins_wrong"),
    );
    expect(screen.getByRole("button", { name: i18n.t("tools:convert.run") })).toBeDisabled();
  });
});
