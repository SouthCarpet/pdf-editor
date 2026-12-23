// Plan 050 task D2-UX (R4, R5): the Text tool on a scanned page used to
// say "No editable text runs on this document" - true, but it never told
// the user why, or what to do about it. On a page with no text layer it
// now explains the scan and offers "Nájsť polia" (switch to Forms and run
// detection) and "Spustiť OCR" (the existing OCR entry point), while
// keeping the "add new text" button.
import { describe, it, expect, beforeEach, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { hasUnsavedWork } from "@/lib/unsavedWork";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { EditTextPanel } from "../EditTextPanel";

const DOC_PATH = "A:\\scans\\timesheet-scan.pdf";
const CHOSEN = "A:\\scans\\timesheet-scan.edited.pdf";
const WORK = "C:\\Users\\me\\AppData\\Roaming\\PdfEditor\\PdfEditor\\data\\work\\edited-1.pdf";

const mocks = vi.hoisted(() => ({
  extractRunsCmd: vi.fn(),
  detectScannedPdf: vi.fn(),
  autosavePut: vi.fn(),
  replaceRunCmd: vi.fn(),
  workFilePath: vi.fn(),
  deleteWorkFiles: vi.fn(),
  saveDocument: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    extractRunsCmd: mocks.extractRunsCmd,
    detectScannedPdf: mocks.detectScannedPdf,
    autosavePut: mocks.autosavePut,
    replaceRunCmd: mocks.replaceRunCmd,
    workFilePath: mocks.workFilePath,
    deleteWorkFiles: mocks.deleteWorkFiles,
    saveDocument: mocks.saveDocument,
  },
}));

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

describe("EditTextPanel on a scanned page", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    vi.clearAllMocks();
    useWorkspace.setState({
      editSubTool: "text",
      ocrPromptOpen: false,
      autoDetectFormsRequest: 0,
    });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC_PATH, path: DOC_PATH, pageCount: 1, dirty: false });
    mocks.extractRunsCmd.mockResolvedValue({ status: "ok", data: [] });
  });

  it("explains the scan and offers Nájsť polia + Spustiť OCR, keeping the add-new-text button", async () => {
    mocks.detectScannedPdf.mockResolvedValue({
      status: "ok",
      data: { is_likely_scanned: true, avg_chars_per_page: 0, total_pages: 1 },
    });

    render(<EditTextPanel docPath={DOC_PATH} />);

    expect(await screen.findByText("Táto strana je naskenovaný obrázok")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Nájsť polia" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Spustiť OCR" })).toBeInTheDocument();
    // R7c (plan 050 D2-UX-2): the button used the hardcoded English string
    // "Add new text…" instead of the existing `edit_text.add_new_text` key,
    // so a Slovak session saw untranslated English here.
    expect(screen.getByRole("button", { name: "Pridať nový text" })).toBeInTheDocument();
    // The plain "no text at all" message does not also show.
    expect(
      screen.queryByText("Na tejto strane sa nenašiel žiadny upraviteľný text."),
    ).not.toBeInTheDocument();
  });

  it("Nájsť polia switches to the Forms sub-tool and requests detection", async () => {
    mocks.detectScannedPdf.mockResolvedValue({
      status: "ok",
      data: { is_likely_scanned: true, avg_chars_per_page: 0, total_pages: 1 },
    });
    const user = userEvent.setup();
    render(<EditTextPanel docPath={DOC_PATH} />);

    await user.click(await screen.findByRole("button", { name: "Nájsť polia" }));

    expect(useWorkspace.getState().editSubTool).toBe("forms");
    expect(useWorkspace.getState().autoDetectFormsRequest).toBe(1);
  });

  it("Spustiť OCR opens the scanned-page OCR dialog", async () => {
    mocks.detectScannedPdf.mockResolvedValue({
      status: "ok",
      data: { is_likely_scanned: true, avg_chars_per_page: 0, total_pages: 1 },
    });
    const user = userEvent.setup();
    render(<EditTextPanel docPath={DOC_PATH} />);

    await user.click(await screen.findByRole("button", { name: "Spustiť OCR" }));

    expect(useWorkspace.getState().ocrPromptOpen).toBe(true);
  });

  it("shows the plain empty message, not the scan explanation, on a non-scanned page with no runs", async () => {
    mocks.detectScannedPdf.mockResolvedValue({
      status: "ok",
      data: { is_likely_scanned: false, avg_chars_per_page: 900, total_pages: 1 },
    });

    render(<EditTextPanel docPath={DOC_PATH} />);

    expect(
      await screen.findByText("Na tejto strane sa nenašiel žiadny upraviteľný text."),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Nájsť polia" })).not.toBeInTheDocument();
  });
});

// Plan 050 task D2-UX-2 (R1): an in-progress (not yet Applied) text-run
// edit is real unsaved work - `hasUnsavedWork` must see it, the same as a
// pending annotation, so the close guard warns instead of losing it
// silently.
describe("EditTextPanel text-draft dirty tracking", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    vi.clearAllMocks();
    useWorkspace.setState({
      editSubTool: "text",
      ocrPromptOpen: false,
      autoDetectFormsRequest: 0,
    });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC_PATH, path: DOC_PATH, pageCount: 1, dirty: false });
    resetFakeBridge();
    fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
    mocks.workFilePath.mockResolvedValue({ status: "ok", data: WORK });
    mocks.deleteWorkFiles.mockResolvedValue({ status: "ok", data: null });
    mocks.saveDocument.mockResolvedValue({ status: "ok", data: null });
    mocks.detectScannedPdf.mockResolvedValue({
      status: "ok",
      data: { is_likely_scanned: false, avg_chars_per_page: 900, total_pages: 1 },
    });
    mocks.extractRunsCmd.mockResolvedValue({
      status: "ok",
      data: [
        {
          page: 0,
          text: "Hello",
          bbox: [0, 0, 10, 10],
          operator_index: 0,
          font: "Helvetica",
          font_size: 12,
        },
      ],
    });
  });

  it("marks the document dirty once the user edits a selected run, clean before that", async () => {
    const user = userEvent.setup();
    render(<EditTextPanel docPath={DOC_PATH} />);

    await user.click(await screen.findByText(/Hello/));
    expect(hasUnsavedWork(DOC_PATH)).toBe(false);

    const input = screen.getByDisplayValue("Hello");
    await user.clear(input);
    await user.type(input, "Ahoj");

    expect(hasUnsavedWork(DOC_PATH)).toBe(true);
  });

  it("clears the dirty flag once Apply succeeds", async () => {
    mocks.replaceRunCmd.mockResolvedValue({ status: "ok", data: null });

    const user = userEvent.setup();
    render(<EditTextPanel docPath={DOC_PATH} />);

    await user.click(await screen.findByText(/Hello/));
    const input = screen.getByDisplayValue("Hello");
    await user.clear(input);
    await user.type(input, "Ahoj");
    expect(hasUnsavedWork(DOC_PATH)).toBe(true);

    await user.click(screen.getByRole("button", { name: /Použiť/ }));

    await vi.waitFor(() => expect(hasUnsavedWork(DOC_PATH)).toBe(false));
  });

  it("clears the dirty flag when the selection changes without applying", async () => {
    mocks.extractRunsCmd.mockResolvedValue({
      status: "ok",
      data: [
        { page: 0, text: "Hello", bbox: [0, 0, 10, 10], operator_index: 0, font: "H", font_size: 12 },
        { page: 0, text: "World", bbox: [0, 0, 10, 10], operator_index: 1, font: "H", font_size: 12 },
      ],
    });
    const user = userEvent.setup();
    render(<EditTextPanel docPath={DOC_PATH} />);

    await user.click(await screen.findByText(/Hello/));
    const input = screen.getByDisplayValue("Hello");
    await user.clear(input);
    await user.type(input, "Ahoj");
    expect(hasUnsavedWork(DOC_PATH)).toBe(true);

    await user.click(screen.getByText(/World/));
    expect(hasUnsavedWork(DOC_PATH)).toBe(false);
  });
});

// Plan 177 A1, task 3 (spec 6.8): Apply writes the edit into an app work
// file, saves it at the chosen path, and the tab then shows that file.
describe("EditTextPanel save path", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    vi.clearAllMocks();
    useWorkspace.setState({ editSubTool: "text", ocrPromptOpen: false, autoDetectFormsRequest: 0 });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC_PATH, path: DOC_PATH, pageCount: 1, dirty: false });
    resetFakeBridge();
    fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
    mocks.workFilePath.mockResolvedValue({ status: "ok", data: WORK });
    mocks.deleteWorkFiles.mockResolvedValue({ status: "ok", data: null });
    mocks.saveDocument.mockResolvedValue({ status: "ok", data: null });
    mocks.detectScannedPdf.mockResolvedValue({
      status: "ok",
      data: { is_likely_scanned: false, avg_chars_per_page: 900, total_pages: 1 },
    });
    mocks.extractRunsCmd.mockResolvedValue({
      status: "ok",
      data: [
        { page: 0, text: "Hello", bbox: [0, 0, 10, 10], operator_index: 3, font: "H", font_size: 12 },
      ],
    });
  });

  async function editHelloToAhoj() {
    const user = userEvent.setup();
    render(<EditTextPanel docPath={DOC_PATH} />);
    await user.click(await screen.findByText(/Hello/));
    const input = screen.getByDisplayValue("Hello");
    await user.clear(input);
    await user.type(input, "Ahoj");
    await user.click(screen.getByRole("button", { name: /Apply/i }));
  }

  it("edit_text_apply_saves_the_work_file_and_the_next_edit_starts_from_it", async () => {
    mocks.replaceRunCmd.mockResolvedValue({ status: "ok", data: null });

    await editHelloToAhoj();

    await vi.waitFor(() => expect(mocks.extractRunsCmd).toHaveBeenLastCalledWith(CHOSEN));
    expect(mocks.replaceRunCmd.mock.calls[0]?.[0]).toMatchObject({
      input: DOC_PATH,
      output: WORK,
      operator_index: 3,
      new_text: "Ahoj",
    });
    expect(mocks.saveDocument).toHaveBeenCalledWith(WORK, CHOSEN, null);
    expect(useDocuments.getState().documents.get(DOC_PATH)?.savedPath).toBe(CHOSEN);
  });

  // Fix round 1, finding 4: a save over the file the tab already shows keeps
  // the same path but writes new bytes. The text runs come from those bytes,
  // so the next edit names a run that exists in the saved file.
  it("a second edit after a save over the same file works on the new runs", async () => {
    useDocuments.getState().setSavedPath(DOC_PATH, CHOSEN);
    mocks.replaceRunCmd.mockResolvedValue({ status: "ok", data: null });
    mocks.extractRunsCmd
      .mockResolvedValueOnce({
        status: "ok",
        data: [{ page: 0, text: "Hello", bbox: [0, 0, 10, 10], operator_index: 3, font: "H", font_size: 12 }],
      })
      .mockResolvedValue({
        status: "ok",
        data: [{ page: 0, text: "Ahoj", bbox: [0, 0, 10, 10], operator_index: 5, font: "H", font_size: 12 }],
      });

    await editHelloToAhoj();
    const user = userEvent.setup();
    await user.click(await screen.findByText(/Ahoj/));
    const input = screen.getByDisplayValue("Ahoj");
    await user.clear(input);
    await user.type(input, "Servus");
    await user.click(screen.getByRole("button", { name: /Apply/i }));

    await vi.waitFor(() => expect(mocks.replaceRunCmd).toHaveBeenCalledTimes(2));
    expect(mocks.replaceRunCmd.mock.calls[1]?.[0]).toMatchObject({
      input: CHOSEN,
      operator_index: 5,
      new_text: "Servus",
    });
  });

  it("the scan check reads the saved bytes again after a save over the same file", async () => {
    useDocuments.getState().setSavedPath(DOC_PATH, CHOSEN);
    mocks.replaceRunCmd.mockResolvedValue({ status: "ok", data: null });
    mocks.extractRunsCmd
      .mockResolvedValueOnce({
        status: "ok",
        data: [{ page: 0, text: "Hello", bbox: [0, 0, 10, 10], operator_index: 3, font: "H", font_size: 12 }],
      })
      .mockResolvedValue({ status: "ok", data: [] });
    mocks.detectScannedPdf
      .mockResolvedValueOnce({
        status: "ok",
        data: { is_likely_scanned: false, avg_chars_per_page: 900, total_pages: 1 },
      })
      .mockResolvedValue({
        status: "ok",
        data: { is_likely_scanned: true, avg_chars_per_page: 0, total_pages: 1 },
      });

    await editHelloToAhoj();

    expect(
      await screen.findByText(i18n.t("workspace:edit_text.scanned_title")),
    ).toBeInTheDocument();
    expect(mocks.detectScannedPdf).toHaveBeenLastCalledWith(CHOSEN);
  });

  // The current encoding_mismatch handling stays: the banner offers the
  // redaction fallback, and nothing is saved.
  it("edit_text_encoding_mismatch_offers_the_fallback_and_saves_nothing", async () => {
    mocks.replaceRunCmd.mockResolvedValue({
      status: "error",
      error: { key: "encoding_mismatch", data: { detail: "no glyph for Ahoj" } },
    });

    await editHelloToAhoj();

    expect(await screen.findByText("no glyph for Ahoj")).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Use redaction replacement" }),
    ).toBeInTheDocument();
    expect(mocks.saveDocument).not.toHaveBeenCalled();
    expect(mocks.deleteWorkFiles).toHaveBeenCalledWith([WORK]);
    expect(useDocuments.getState().documents.get(DOC_PATH)?.savedPath).toBeUndefined();
  });
});
