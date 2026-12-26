// Plan 177 A4, part O, Step 1, and N8: what the Text panel and the OCR panel
// show for a page that is an image. Oracle: Step 3 of the plan (the message,
// the language, one main button, "More options", "Find fields" in the Text
// panel) and controller calls 11 and 14.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import i18n from "@/i18n";

const mocks = vi.hoisted(() => ({
  pageIsImageCmd: vi.fn(),
  extractRunsCmd: vi.fn(),
  listOcrBackends: vi.fn(),
  ocrPdfCmd: vi.fn(),
  workFilePath: vi.fn(),
  deleteWorkFiles: vi.fn(),
  saveDocument: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: mocks }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { ok, ocrResult } from "@/test/saveDisk";
import { useAppStore } from "@/stores/appStore";
import { useDocuments } from "@/stores/documentStore";
import { useOcrBackendsStore } from "@/stores/ocrBackendsStore";
import { useOcrRuns } from "@/stores/ocrRunStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { EditTextPanel } from "../tools/EditTextPanel";
import { OcrEditPanel } from "../tools/OcrEditPanel";

const DOC = "A:\\scans\\minutes.pdf";
const CHOSEN = "A:\\scans\\minutes.ocr.pdf";
const MESSAGE = "This page is an image. Run OCR to edit its text.";
/** In this document the pages 1 and 3 have text, and page 2 is a scan. */
const SCANNED_PAGE = 1;

const PANELS = {
  text: (pageIndex: number) => <EditTextPanel docPath={DOC} pageIndex={pageIndex} />,
  ocr: (pageIndex: number) => (
    <OcrEditPanel
      docPath={DOC}
      pageIndex={pageIndex}
      words={[]}
      selectedIds={new Set()}
      loading={false}
      layerNotice="no_layer"
      onClearSelection={() => {}}
    />
  ),
};
const BOTH = Object.keys(PANELS) as (keyof typeof PANELS)[];

function installed(languages: string[]) {
  mocks.listOcrBackends.mockResolvedValue([
    {
      id: "tesseract",
      display_name: "Tesseract",
      supports_multi_language: true,
      available: true,
      supported_languages: languages,
      unavailable_reason: null,
    },
  ]);
}

function show(panel: () => React.ReactNode) {
  const root = createRootRoute();
  const page = (path: string, component: () => React.ReactNode) =>
    createRoute({ getParentRoute: () => root, path, component });
  const router = createRouter({
    routeTree: root.addChildren([page("/", panel), page("/settings", () => <p>Settings page</p>)]),
    history: createMemoryHistory({ initialEntries: ["/"] }),
  });
  return render(<RouterProvider router={router as never} />);
}

const runButton = () => screen.findByRole("button", { name: "Run OCR on this page" });
const languageList = () =>
  screen.findByRole("combobox", { name: "Language of the text" }) as Promise<HTMLSelectElement>;
/** The look of a main button; the other buttons have none of it. */
const mainButtons = () =>
  screen.getAllByRole("button").filter((button) => button.className.includes("k-btn-primary"));

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  vi.clearAllMocks();
  resetFakeBridge();
  installed(["eng", "slk"]);
  mocks.pageIsImageCmd.mockImplementation(async (_path: string, page: number) =>
    ok(page === SCANNED_PAGE),
  );
  mocks.extractRunsCmd.mockResolvedValue(ok([]));
  mocks.workFilePath.mockResolvedValue(ok("W:\\work\\ocr-1.pdf"));
  mocks.deleteWorkFiles.mockResolvedValue(ok(null));
  mocks.saveDocument.mockResolvedValue(ok(null));
  mocks.ocrPdfCmd.mockResolvedValue(ok(ocrResult(CHOSEN, [SCANNED_PAGE], 0)));
  fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
  useOcrBackendsStore.setState(useOcrBackendsStore.getInitialState(), true);
  useOcrRuns.setState(useOcrRuns.getInitialState(), true);
  useAppStore.setState({ ocrLanguage: null });
  useWorkspace.setState({ editSubTool: "text", ocrPromptOpen: false, autoDetectFormsRequest: 0, activePage: 0 });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 3, dirty: false });
});

describe.each(BOTH)("the %s panel", (name) => {
  it("n8_offers_ocr_on_a_scanned_page_inside_a_text_document", async () => {
    show(() => PANELS[name](SCANNED_PAGE));

    expect(await screen.findByText(MESSAGE)).toBeInTheDocument();
    expect(mocks.pageIsImageCmd).toHaveBeenCalledWith(DOC, SCANNED_PAGE);
  });

  it("n8_does_not_offer_ocr_of_this_page_on_a_page_with_text", async () => {
    show(() => PANELS[name](0));

    await waitFor(() => expect(mocks.pageIsImageCmd).toHaveBeenCalledWith(DOC, 0));
    await act(async () => {});
    expect(screen.queryByText(MESSAGE)).toBeNull();
    expect(screen.queryByRole("button", { name: "Run OCR on this page" })).toBeNull();
  });

  it("runs OCR on the page of the panel and saves it through one replace", async () => {
    const user = userEvent.setup();
    show(() => PANELS[name](SCANNED_PAGE));
    await user.click(await runButton());

    await waitFor(() => expect(mocks.saveDocument).toHaveBeenCalledTimes(1));
    const [{ input, output, options }] = mocks.ocrPdfCmd.mock.calls[0];
    expect({ input, output, pages: options.pages, language: options.language }).toEqual({
      input: DOC,
      output: "W:\\work\\ocr-1.pdf",
      pages: { page: SCANNED_PAGE },
      language: "eng",
    });
    expect(mocks.saveDocument).toHaveBeenCalledWith("W:\\work\\ocr-1.pdf", CHOSEN, null);
  });

  it("the run keeps the page it started with when the user changes the page", async () => {
    const user = userEvent.setup();
    let pick = (_path: string) => {};
    fakeBridge.pickSavePath.mockReturnValue(new Promise((done) => (pick = done)));
    const view = render(<PageSwitch panel={PANELS[name]} />);
    await user.click(await runButton());
    await user.click(screen.getByRole("button", { name: "Next page" }));
    pick(CHOSEN);

    await waitFor(() => expect(mocks.ocrPdfCmd).toHaveBeenCalled());
    expect(mocks.ocrPdfCmd.mock.calls[0][0].options.pages).toEqual({ page: SCANNED_PAGE });
    view.unmount();
  });

  it("ocr_with_no_language_sends_to_components", async () => {
    const user = userEvent.setup();
    installed([]);
    show(() => PANELS[name](SCANNED_PAGE));

    await user.click(await screen.findByRole("link", { name: "Open Settings, Components" }));
    expect(await screen.findByText("Settings page")).toBeInTheDocument();
    expect(mocks.ocrPdfCmd).not.toHaveBeenCalled();
  });

  it("cannot start OCR without a language or during a run", async () => {
    installed([]);
    const view = show(() => PANELS[name](SCANNED_PAGE));
    await screen.findByRole("link", { name: "Open Settings, Components" });
    expect(await runButton()).toBeDisabled();
    expect(screen.getByRole("button", { name: "More options" })).toBeDisabled();
    view.unmount();

    installed(["eng"]);
    fakeBridge.pickSavePath.mockReturnValue(new Promise(() => {}));
    show(() => PANELS[name](SCANNED_PAGE));
    await waitFor(async () => expect(await runButton()).toBeEnabled());
    await userEvent.click(await runButton());
    expect(await runButton()).toBeDisabled();
  });
});

/** A panel beside a page control. */
function PageSwitch({ panel }: { panel: (pageIndex: number) => React.ReactNode }) {
  const page = useWorkspace((s) => s.activePage);
  return (
    <>
      <button type="button" onClick={() => useWorkspace.setState({ activePage: 2 })}>
        Next page
      </button>
      {panel(page === 2 ? 2 : SCANNED_PAGE)}
    </>
  );
}

it("ocr_action_is_the_same_in_both_panels", async () => {
  const shown: string[] = [];
  for (const name of BOTH) {
    const view = show(() => PANELS[name](SCANNED_PAGE));
    await languageList();
    const action = screen.getByRole("region", { name: "Text recognition" });
    shown.push(action.innerHTML.replace(/_r_\w+_/g, ""));
    view.unmount();
  }
  expect(shown[0]).toContain(MESSAGE);
  expect(shown[1]).toBe(shown[0]);
});

describe("the Text panel on a scanned page", () => {
  it("scanned_page_text_panel_offers_ocr", async () => {
    const user = userEvent.setup();
    show(() => PANELS.text(SCANNED_PAGE));

    const action = await screen.findByRole("region", { name: "Text recognition" });
    expect(within(action).getByText(MESSAGE)).toBeInTheDocument();
    expect((await languageList()).value).toBe("eng");
    expect(mainButtons()).toEqual([await runButton()]);
    expect(screen.getByRole("button", { name: "Find fields" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Add new text" })).toBeInTheDocument();
    // "No text" beside the reason for it would say the same thing twice.
    expect(screen.queryByText(i18n.t("workspace:edit_text.no_runs"))).toBeNull();

    await user.click(within(action).getByRole("button", { name: "More options" }));
    expect(useWorkspace.getState().ocrPromptOpen).toBe(true);
    await user.click(screen.getByRole("button", { name: "Find fields" }));
    expect(useWorkspace.getState().editSubTool).toBe("forms");
    expect(useWorkspace.getState().autoDetectFormsRequest).toBe(1);
  });

  it("stops the edit of a text while OCR runs, and OCR while an edit is open", async () => {
    const user = userEvent.setup();
    mocks.extractRunsCmd.mockResolvedValue(
      ok([{ page: 0, text: "Hello", bbox: [0, 0, 10, 10], operator_index: 0, font: "H", font_size: 12 }]),
    );
    show(() => PANELS.text(SCANNED_PAGE));
    await waitFor(async () => expect(await runButton()).toBeEnabled());
    await user.click(await screen.findByText(/Hello/));
    const text = screen.getByDisplayValue("Hello");
    await user.type(text, "!");

    expect(await runButton()).toBeDisabled();
    expect(screen.getByText("Apply the text edit first, or select another text.")).toBeVisible();
    expect(mainButtons()).toEqual([screen.getByRole("button", { name: /Apply/ })]);

    act(() => {
      useDocuments.getState().markDirty(DOC, false);
      useOcrRuns.getState().set(DOC, {
        kind: "run",
        jobId: "1",
        pages: "image_pages",
        reading: true,
        progress: null,
        cancelled: false,
      });
    });
    expect(text).toBeDisabled();
    expect(screen.getByRole("button", { name: /Apply/ })).toBeDisabled();
  });
});

// Plan 177 A4, fix round 1, L5.
it("the Text panel says that a page with no text and no scan has no editable text", async () => {
  show(() => PANELS.text(0));

  expect(await screen.findByText("No editable text found on this page.")).toBeInTheDocument();
});

describe("the OCR panel on a page with no layer", () => {
  it("opens OCR of the scanned pages from a page that is no scan", async () => {
    const user = userEvent.setup();
    show(() => PANELS.ocr(0));

    await user.click(await screen.findByRole("button", { name: "Run OCR on other pages" }));
    expect(useWorkspace.getState().ocrPromptOpen).toBe(true);
  });
});

// Plan 177 A4, fix round 1, L1: "not known yet" is not "no". The answer of the
// page check comes when the test says so.
describe("a panel before the page check answers", () => {
  const NO = { text: "No editable text found on this page.", ocr: "Run OCR on other pages" };
  const LOADING = { text: "Loading text…", ocr: "Reading OCR words..." };

  /** Holds each page check. `answer` ends the check of one page. */
  function holdChecks() {
    const waiting = new Map<number, (result: unknown) => void>();
    const failing = new Map<number, (reason: Error) => void>();
    mocks.pageIsImageCmd.mockImplementation(
      (_path: string, page: number) =>
        new Promise((done, fail) => {
          waiting.set(page, done);
          failing.set(page, fail);
        }),
    );
    return {
      answer: (page: number, isImage: boolean) => act(async () => waiting.get(page)!(ok(isImage))),
      refuse: (page: number) => act(async () => waiting.get(page)!({ status: "error", error: {} })),
      crash: (page: number) => act(async () => failing.get(page)!(new Error("no backend"))),
    };
  }

  const saysNo = (name: keyof typeof PANELS) =>
    screen.queryByText(NO[name]) !== null || screen.queryByRole("button", { name: NO[name] }) !== null;

  it.each(BOTH)("the %s panel shows its loading line, then the way to OCR", async (name) => {
    const checks = holdChecks();
    show(() => PANELS[name](SCANNED_PAGE));

    expect(await screen.findByText(LOADING[name])).toBeInTheDocument();
    expect(saysNo(name)).toBe(false);
    expect(screen.queryByText(MESSAGE)).toBeNull();

    await checks.answer(SCANNED_PAGE, true);
    expect(await screen.findByText(MESSAGE)).toBeInTheDocument();
    expect(screen.queryByText(LOADING[name])).toBeNull();
    expect(saysNo(name)).toBe(false);
  });

  it.each(BOTH)("the %s panel says no only after the answer no", async (name) => {
    const checks = holdChecks();
    show(() => PANELS[name](0));
    await screen.findByText(LOADING[name]);
    expect(saysNo(name)).toBe(false);

    await checks.answer(0, false);
    await waitFor(() => expect(saysNo(name)).toBe(true));
    expect(screen.queryByText(LOADING[name])).toBeNull();
  });

  it.each(BOTH)("the %s panel takes a check that ends with an error as no", async (name) => {
    for (const end of ["refuse", "crash"] as const) {
      const checks = holdChecks();
      const view = show(() => PANELS[name](0));
      await screen.findByText(LOADING[name]);

      await checks[end](0);

      await waitFor(() => expect(saysNo(name)).toBe(true));
      view.unmount();
    }
  });

  it.each(BOTH)("the %s panel does not show the answer of the page before", async (name) => {
    const user = userEvent.setup();
    const checks = holdChecks();
    render(<PageSwitch panel={PANELS[name]} />);
    await screen.findByText(LOADING[name]);
    await user.click(screen.getByRole("button", { name: "Next page" }));

    await checks.answer(SCANNED_PAGE, true);

    expect(screen.queryByText(MESSAGE)).toBeNull();
    expect(saysNo(name)).toBe(false);
    expect(screen.getByText(LOADING[name])).toBeInTheDocument();
  });

  it.each(BOTH)("the %s panel of a tab that closes during the check changes nothing", async (name) => {
    const errors = vi.spyOn(console, "error");
    const checks = holdChecks();
    const view = show(() => PANELS[name](SCANNED_PAGE));
    await screen.findByText(LOADING[name]);
    act(() => useDocuments.getState().close(DOC));
    view.unmount();

    await checks.answer(SCANNED_PAGE, true);

    expect(document.body).toHaveTextContent("");
    expect(errors).not.toHaveBeenCalled();
    errors.mockRestore();
  });
});

describe("the first language", () => {
  it.each([
    ["the last used one", "slk", "en-GB", ["eng", "slk"], "slk"],
    ["two last used ones", "slk+eng", "en-GB", ["eng", "slk"], "slk+eng"],
    ["the language of the interface when the last one is gone", "deu", "sk", ["eng", "slk"], "slk"],
    ["English", null, "sk", ["ces", "eng"], "eng"],
    ["the first one", null, "sk", ["ces", "fra"], "ces"],
  ])("is %s", async (_name, lastUsed, locale, languages, expected) => {
    await i18n.changeLanguage(locale);
    installed(languages);
    useAppStore.setState({ ocrLanguage: lastUsed });
    show(() => PANELS.text(SCANNED_PAGE));

    const list = await screen.findByRole("combobox");
    expect((list as HTMLSelectElement).value).toBe(expected);
  });

  it("has its name, not its code", async () => {
    show(() => PANELS.text(SCANNED_PAGE));
    const names = [...(await languageList()).options].map((option) => option.text);
    expect(names).toEqual(["English", "Slovak"]);
  });
});
