// OCR in the workspace, on the path of the user (plan 177 A4, part O): the
// action in the Text panel, the dialog, the card of the run, the result in
// the same tab.
//
// Plan 062 T1.2: the dialog opens only from the action, never on its own.
//
// Follows the render pattern and Tauri-bridge mocking already established
// by `WorkspaceRoute.updateDepth.test.tsx`.
import { describe, it, expect, beforeAll, beforeEach, vi } from "vitest";
import { act, render, screen, within, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createMemoryHistory, createRouter, RouterProvider } from "@tanstack/react-router";
import "@/i18n";
import i18n from "@/i18n";
import { routeTree } from "@/routeTree.gen";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { useOcrRuns } from "@/stores/ocrRunStore";

const SEPARATOR = String.fromCharCode(92);
const DOC_PATH = ["A:", "scans", "timesheet-scan.pdf"].join(SEPARATOR);
const OCR_OUT = ["A:", "scans", "timesheet-scan.ocr.pdf"].join(SEPARATOR);
const WORK = ["W:", "work", "ocr-1.pdf"].join(SEPARATOR);

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const commandFakes = vi.hoisted(() => ({
  // No signature: the default answer of the proxy, a list, is not an answer here.
  signatureState: vi.fn(async () => ({ status: "ok", data: null })),
  signedFileIsKept: vi.fn(async () => ({ status: "ok", data: false })),
  openDocument: vi.fn(),
  pageIsImageCmd: vi.fn(),
  cancelJob: vi.fn(),
  workFilePath: vi.fn(),
  saveDocument: vi.fn(),
  extractRunsCmd: vi.fn(),
  ocrPdfCmd: vi.fn(),
  // Unlike the other commands mocked here, `listOcrBackends` is not
  // typedError-wrapped (`OcrBackendInfo[]`, not `{status,data}`) - the
  // Proxy default below would hand `useOcrBackends` a `{status,data}`
  // object and its `.find` call would throw. This has to return a plain
  // array. OCR can start only when a language is installed.
  listOcrBackends: vi.fn(async () => [
    {
      id: "tesseract",
      display_name: "Tesseract",
      supports_multi_language: true,
      available: true,
      supported_languages: ["eng"],
      unavailable_reason: null,
    },
  ]),
}));
vi.mock("@/bindings", () => ({
  commands: new Proxy(commandFakes, {
    get(target, property: string) {
      if (property in target) return target[property as keyof typeof target];
      return vi.fn(async () => ({ status: "ok", data: [] }));
    },
  }),
}));

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));

// The real hook needs the pdf.js worker, which jsdom has no use for.
vi.mock("@/hooks/usePdfDocument", () => ({
  usePdfDocument: (path: string | null) =>
    path
      ? {
          pdf: {
            numPages: 1,
            getPage: async () => ({ getViewport: () => ({ width: 600, height: 850 }) }),
          },
          numPages: 1,
        }
      : null,
}));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";

function renderWorkspace(initialPath = DOC_PATH) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } });
  const router = createRouter({
    routeTree,
    history: createMemoryHistory({
      initialEntries: ["/workspace/" + encodeURIComponent(initialPath)],
    }),
  });
  return render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router as never} />
    </QueryClientProvider>,
  );
}

type Reporter = (progress: { done: number; total: number }) => void;

function scannedOcrResult() {
  return {
    status: "ok" as const,
    data: {
      output_paths: [OCR_OUT],
      pages_processed: 1,
      skipped_pages: 2,
      characters_recognized: 245,
      average_confidence: 90,
      page_confidences: [],
      low_confidence_pages: [],
      cache_hits: 0,
      engine: "tesseract",
      backend_notice: null,
    },
  };
}

describe("workspace route OCR flow (plan 062 T1.2/T1.4)", () => {
  beforeAll(() => {
    if (typeof window.matchMedia !== "function") {
      Object.defineProperty(window, "matchMedia", {
        value: (query: string) => ({
          matches: false,
          media: query,
          onchange: null,
          addListener: () => {},
          removeListener: () => {},
          addEventListener: () => {},
          removeEventListener: () => {},
          dispatchEvent: () => false,
        }),
      });
    }
    if (typeof window.ResizeObserver !== "function") {
      window.ResizeObserver = class {
        observe() {}
        unobserve() {}
        disconnect() {}
      };
    }
  });

  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    vi.clearAllMocks();
    resetFakeBridge();

    commandFakes.openDocument.mockImplementation(async (p: string) => ({
      status: "ok",
      data: { path: p, page_count: 1 },
    }));
    // The original is a scan with no text layer; the OCR output is not.
    commandFakes.pageIsImageCmd.mockImplementation(async (p: string) => ({
      status: "ok",
      data: p !== OCR_OUT,
    }));
    commandFakes.cancelJob.mockResolvedValue({ status: "ok", data: null });
    commandFakes.workFilePath.mockResolvedValue({ status: "ok", data: WORK });
    commandFakes.saveDocument.mockResolvedValue({ status: "ok", data: null });
    commandFakes.extractRunsCmd.mockImplementation(async (p: string) => ({
      status: "ok",
      data:
        p === OCR_OUT
          ? [
              {
                page: 0,
                text: "timesheet-scan",
                bbox: [0, 0, 10, 10],
                operator_index: 0,
                font: "Helvetica",
                font_size: 12,
              },
            ]
          : [],
    }));
    commandFakes.ocrPdfCmd.mockResolvedValue(scannedOcrResult());

    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useCloseGuard.setState({ pending: null });
    useOcrRuns.setState(useOcrRuns.getInitialState(), true);
    useWorkspace.setState({
      activeTool: "edit",
      editSubTool: "text",
      activePage: 0,
      zoomByDoc: {},
      ocrPromptOpen: false,
      autoDetectFormsRequest: 0,
    });
    localStorage.setItem("onboarded", "1");
  });

  const RUN_PAGE = "Spustiť OCR na tejto strane";
  // The first render of the route takes long on a busy PC.
  const SLOW = { timeout: 5_000 };
  const runPage = () => screen.findByRole("button", { name: RUN_PAGE }, SLOW);
  const enabledRunPage = () =>
    waitFor(() => {
      const button = screen.getByRole("button", { name: RUN_PAGE });
      expect(button).toBeEnabled();
      return button;
    }, SLOW);

  /** OCR that ends when the test says so. */
  function holdOcr(answer: unknown = scannedOcrResult()) {
    let release = () => {};
    let report: Reporter = () => {};
    commandFakes.ocrPdfCmd.mockImplementation((_args: unknown, channel: { onmessage: Reporter }) => {
      report = (progress) => channel.onmessage(progress);
      return new Promise((done) => (release = () => done(answer)));
    });
    return { release: () => release(), report: (done: number, total: number) => report({ done, total }) };
  }

  it("does not open the OCR prompt automatically when a scanned document opens (R1)", async () => {
    renderWorkspace();

    await runPage();
    expect(useWorkspace.getState().ocrPromptOpen).toBe(false);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("n9_one_click_puts_the_words_into_the_same_tab", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(OCR_OUT);
    const user = userEvent.setup();
    renderWorkspace();
    await user.click(await enabledRunPage());

    // The Text panel lists the words, and the page is no image any more.
    await screen.findByText("p1");
    expect(screen.queryByRole("button", { name: RUN_PAGE })).toBeNull();
    expect([...useDocuments.getState().documents.keys()]).toEqual([DOC_PATH]);
    expect(useDocuments.getState().activeDocId).toBe(DOC_PATH);
    expect(commandFakes.saveDocument).toHaveBeenCalledWith(WORK, OCR_OUT, null);

    const card = screen.getByRole("region", { name: "OCR je dokončené" });
    expect(within(card).getByText(/timesheet-scan\.ocr\.pdf/)).toBeInTheDocument();
    expect(within(card).getByText(/1 strana/)).toHaveTextContent("245");
    expect(within(card).getByText(/Preskočené 2 strany/)).toBeInTheDocument();
    await user.click(within(card).getByRole("button"));
    expect(screen.queryByRole("region", { name: "OCR je dokončené" })).toBeNull();
  });

  it("the dialog runs the whole document, and the card shows the pages and Cancel", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(OCR_OUT);
    const ocr = holdOcr({ status: "error", error: { key: "cancelled", data: {} } });
    const user = userEvent.setup();
    renderWorkspace();
    await enabledRunPage();
    await user.click(screen.getByRole("button", { name: "Ďalšie možnosti" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("radio", { name: "Celý dokument" }));
    await user.click(within(dialog).getByRole("button", { name: "Spustiť OCR" }));

    const card = await screen.findByRole("region", { name: "OCR prebieha" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(commandFakes.ocrPdfCmd.mock.calls[0][0].options.pages).toBe("image_pages");
    expect(commandFakes.ocrPdfCmd).toHaveBeenCalledTimes(1);
    // "More options" is disabled during the run, so the screen takes the focus.
    await waitFor(() => expect(document.activeElement).toBe(document.querySelector("main")));
    act(() => ocr.report(3, 10));
    expect(within(card).getByText("Hotové strany: 3 z 10")).toBeInTheDocument();
    expect(within(card).getByRole("progressbar")).toHaveAttribute("aria-valuenow", "3");

    await user.click(within(card).getByRole("button", { name: "Zrušiť OCR" }));
    const [{ job_id }] = commandFakes.ocrPdfCmd.mock.calls[0];
    expect(commandFakes.cancelJob).toHaveBeenCalledWith(job_id);
    await act(async () => ocr.release());
    await waitFor(() => expect(useOcrRuns.getState().byDoc[DOC_PATH]).toBeUndefined());
    expect(commandFakes.saveDocument).not.toHaveBeenCalled();
    await enabledRunPage();
  });

  // Plan 177 A4, fix round 1, L1: the dialog asks about its page on its own,
  // and the answer can come late.
  it.each([
    [true, "Táto strana (1)", "Spustiť OCR"],
    [false, "Celý dokument", "Spustiť OCR"],
  ] as const)("the dialog waits for a late answer, here %s", async (isImage, chosen, start) => {
    const user = userEvent.setup();
    renderWorkspace();
    await enabledRunPage();
    let answer = (_isImage: boolean) => {};
    commandFakes.pageIsImageCmd.mockImplementation(
      () => new Promise((done) => (answer = (data) => done({ status: "ok", data }))),
    );
    await user.click(screen.getByRole("button", { name: "Ďalšie možnosti" }));
    const dialog = await screen.findByRole("dialog");
    const run = () => within(dialog).getByRole("button", { name: start });
    const notAScan = () => within(dialog).queryByText(/nie je sken/);

    expect(within(dialog).getByRole("radio", { name: "Táto strana (1)" })).toBeChecked();
    expect(notAScan()).toBeNull();
    expect(run()).toBeDisabled();
    await waitFor(() => expect(dialog).toContainElement(document.activeElement as HTMLElement));

    await act(async () => answer(isImage));

    expect(within(dialog).getByRole("radio", { name: chosen })).toBeChecked();
    expect(notAScan() !== null).toBe(!isImage);
    expect(run()).toBeEnabled();
    // A control that has the focus and turns disabled loses it in the browser,
    // so the focus must not stay on one.
    await waitFor(() => expect(document.activeElement).toBeEnabled());
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
  });

  it("the card says that a save waits", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(OCR_OUT);
    const ocr = holdOcr();
    const user = userEvent.setup();
    renderWorkspace();
    await user.click(await enabledRunPage());
    const card = await screen.findByRole("region", { name: "OCR prebieha" });
    expect(within(card).getByText("Číta sa strana 1.")).toBeInTheDocument();
    expect(within(card).queryByText(/čaká na koniec OCR/)).toBeNull();

    act(() => useOcrRuns.getState().countWaiting(DOC_PATH, 1));
    expect(within(card).getByText(/čaká na koniec OCR/)).toBeInTheDocument();
    await act(async () => ocr.release());
  });

  it.each([
    [
      "a page that fails",
      { key: "ocr_page_failed", data: { page: 4, cause: { key: "disk_full", data: {} } } },
      "alert",
      /4/,
    ],
    ["no scanned page", { key: "ocr_no_image_page", data: {} }, "region", /sken/],
  ] as const)("the card names %s and says that no file changed", async (_n, error, role, text) => {
    fakeBridge.pickSavePath.mockResolvedValue(OCR_OUT);
    commandFakes.ocrPdfCmd.mockResolvedValue({ status: "error", error });
    const user = userEvent.setup();
    renderWorkspace();
    await user.click(await enabledRunPage());

    const note = await screen.findByText("Žiadny súbor sa nevytvoril ani nezmenil.");
    const card = note.closest("section")!;
    expect(card.getAttribute("role") ?? "region").toBe(role);
    expect(card).toHaveTextContent(text);
    expect(commandFakes.saveDocument).not.toHaveBeenCalled();
  });

  // Plan 177 A1, fix round 1, finding 4: after a save as, the tab shows the
  // saved file, so OCR reads it, not the file the tab was opened with.
  it("runs OCR on the shown file after a save as", async () => {
    const saved = ["A:", "scans", "timesheet-scan.saved.pdf"].join(SEPARATOR);
    fakeBridge.pickSavePath.mockResolvedValue(OCR_OUT);
    const user = userEvent.setup();
    renderWorkspace();
    await runPage();
    act(() => useDocuments.getState().setSavedPath(DOC_PATH, saved));
    await waitFor(() => expect(commandFakes.pageIsImageCmd).toHaveBeenCalledWith(saved, 0));
    await user.click(await enabledRunPage());

    await waitFor(() =>
      expect(commandFakes.ocrPdfCmd).toHaveBeenCalledWith(
        expect.objectContaining({ input: saved, output: WORK }),
        expect.anything(),
      ),
    );
  });

  // Closing asks as today, and both ways out of the document stop the run.
  it.each(["save", "discard"] as const)("closing the tab with %s stops the run", async (way) => {
    fakeBridge.pickSavePath.mockResolvedValue(OCR_OUT);
    const ocr = holdOcr();
    const user = userEvent.setup();
    renderWorkspace();
    await user.click(await enabledRunPage());
    await screen.findByRole("region", { name: "OCR prebieha" });
    act(() => {
      useAnnotations.getState().add(DOC_PATH, {
        type: "note", page: 0, x: 1, y: 1, contents: "x", icon: "comment", color: [0, 0, 0],
      });
    });
    // The save asks for a file of its own.
    fakeBridge.pickSavePath.mockResolvedValue(DOC_PATH.replace(".pdf", ".annotated.pdf"));
    await user.click(screen.getByRole("button", { name: /Zavrieť.*timesheet-scan/ }));
    const guard = await screen.findByRole("dialog");
    expect(commandFakes.cancelJob).not.toHaveBeenCalled();
    const name = i18n.t(way === "save" ? "close_dialog.save" : "close_dialog.discard");
    await user.click(within(guard).getByRole("button", { name }));

    await waitFor(() => expect(commandFakes.cancelJob).toHaveBeenCalled());
    await act(async () => ocr.release());
    await waitFor(() => expect(useDocuments.getState().documents.has(DOC_PATH)).toBe(false));
    expect(commandFakes.saveDocument).not.toHaveBeenCalledWith(WORK, OCR_OUT, null);
  });
});
