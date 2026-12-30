// Plan 177 A6, controller call 28: the metadata fields and OCR on the page of
// Optimize. The texts come from the catalogs; the fields from `bindings.ts`.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { OptimizeOptions } from "@/bindings";
import i18n from "@/i18n";
import { useAppStore } from "@/stores/appStore";
import { useJobsStore } from "@/stores/jobsStore";
import { useOcrBackendsStore } from "@/stores/ocrBackendsStore";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { OptimizeTool } from "../OptimizeTool";

const { optimizePdfCmd, listOcrBackends } = vi.hoisted(() => ({
  optimizePdfCmd: vi.fn(),
  listOcrBackends: vi.fn(),
}));

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({
  commands: {
    optimizePdfCmd,
    listOcrBackends,
    signedFileIsKept: async () => ({ status: "ok", data: false }),
  },
}));
vi.mock("@tanstack/react-router", () => ({
  useSearch: () => ({}),
  Link: ({ children }: { children: React.ReactNode }) => <a href="/settings">{children}</a>,
}));

const text = (key: string, values = {}) => i18n.t(`tools:optimize.${key}`, values);
const box = (key: string) => screen.getByRole("checkbox", { name: text(key) });
const runButton = () => screen.getByRole("button", { name: text("run") });

/** The page with a file and with `languages` on this PC. */
async function open(languages: string[]) {
  listOcrBackends.mockResolvedValue([
    {
      id: "tesseract",
      display_name: "Tesseract",
      supported_languages: languages,
      supports_multi_language: true,
      available: true,
    },
  ]);
  render(<OptimizeTool />);
  fireEvent.click(screen.getByRole("button", { name: i18n.t("open") }));
  await screen.findByTitle("C:\\in\\a.pdf");
  await waitFor(() => expect(useOcrBackendsStore.getState().backends).toHaveLength(1));
}

/** What the run got after a click on its button. */
async function sentOptions(ocrPages = 0): Promise<OptimizeOptions> {
  const data = { output_paths: ["C:\\out\\out.pdf"], ocr_pages: ocrPages };
  optimizePdfCmd.mockResolvedValue({ status: "ok", data });
  fireEvent.click(runButton());
  await waitFor(() => expect(optimizePdfCmd).toHaveBeenCalledOnce());
  return optimizePdfCmd.mock.calls[0][0].options;
}

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  vi.clearAllMocks();
  resetFakeBridge();
  fakeBridge.pickPaths.mockResolvedValue(["C:\\in\\a.pdf"]);
  fakeBridge.pickSavePath.mockResolvedValue("C:\\out\\out.pdf");
  const estimate = { current_bytes: 1000, estimated_bytes: 900, method: "dry_run" };
  fakeBridge.invokeCommand.mockResolvedValue(estimate);
  useJobsStore.setState({ jobs: new Map() });
  useOcrBackendsStore.setState(useOcrBackendsStore.getInitialState(), true);
  useAppStore.setState({ ocrLanguage: null });
});

describe("the metadata fields of Optimize", () => {
  it("all go with the first box, and a field that the user clears stays", async () => {
    const user = userEvent.setup();
    await open([]);

    await user.click(box("remove_metadata"));
    await user.click(box("metadata.title"));

    expect((await sentOptions()).remove_metadata).toEqual([
      "author",
      "subject",
      "keywords",
      "creator",
      "producer",
      "creation_date",
      "mod_date",
    ]);
  });

  it("give the focus back to the first box when the last one goes", async () => {
    const user = userEvent.setup();
    await open([]);
    await user.click(box("remove_metadata"));

    const fields = screen.getByRole("group", { name: text("metadata_fields") });
    for (const field of Array.from(fields.querySelectorAll("input"))) await user.click(field);

    expect(screen.queryByRole("group", { name: text("metadata_fields") })).toBeNull();
    expect(box("remove_metadata")).toHaveFocus();
  });
});

describe("OCR in Optimize", () => {
  it("runs with the languages that the user selects", async () => {
    const user = userEvent.setup();
    await open(["eng", "slk"]);

    await user.click(box("ocr"));
    await user.click(screen.getByRole("button", { name: "slk" }));

    expect((await sentOptions(2)).ocr_language).toBe("eng+slk");
    // OCR of a document and a new OCR step start with this choice.
    expect(useAppStore.getState().ocrLanguage).toBe("eng+slk");
    expect(await screen.findByText(text("ocr_done", { count: 2 }))).toBeInTheDocument();
  });

  it("says when no page is a scan", async () => {
    const user = userEvent.setup();
    await open(["eng"]);
    await user.click(box("ocr"));

    await sentOptions(0);

    expect(await screen.findByText(text("ocr_no_scan"))).toBeInTheDocument();
  });

  it("does not start with no language", async () => {
    const user = userEvent.setup();
    await open(["eng"]);
    await user.click(box("ocr"));
    await user.click(screen.getByRole("button", { name: "eng" }));

    expect(screen.getByText(text("ocr_no_language"))).toBeInTheDocument();
    expect(runButton()).toBeDisabled();
  });

  it("says that no language is installed, with no empty list of languages", async () => {
    const user = userEvent.setup();
    await open([]);

    await user.click(box("ocr"));

    expect(screen.getByText(i18n.t("ocr_languages.none"), { exact: false })).toBeInTheDocument();
    expect(screen.queryByText(i18n.t("ocr_scan.languages"))).toBeNull();
    expect(runButton()).toBeDisabled();
  });

  it("is not in the estimate, and the estimate says so", async () => {
    const user = userEvent.setup();
    await open(["eng"]);

    await user.click(box("ocr"));

    expect(await screen.findByText(new RegExp(text("estimate_no_ocr")))).toBeInTheDocument();
  });
});
