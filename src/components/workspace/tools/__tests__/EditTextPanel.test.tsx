// The Text panel: the text draft, the save path and Apply. What it shows on a
// scanned page is in `../../__tests__/scannedPage.test.tsx`.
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
  pageIsImageCmd: vi.fn(),
  listOcrBackends: vi.fn(),
  autosavePut: vi.fn(),
  replaceRunCmd: vi.fn(),
  workFilePath: vi.fn(),
  deleteWorkFiles: vi.fn(),
  saveDocument: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    extractRunsCmd: mocks.extractRunsCmd,
    pageIsImageCmd: mocks.pageIsImageCmd,
    listOcrBackends: mocks.listOcrBackends,
    autosavePut: mocks.autosavePut,
    replaceRunCmd: mocks.replaceRunCmd,
    workFilePath: mocks.workFilePath,
    deleteWorkFiles: mocks.deleteWorkFiles,
    saveDocument: mocks.saveDocument,
  },
}));

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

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
    mocks.pageIsImageCmd.mockResolvedValue({ status: "ok", data: false });
    mocks.listOcrBackends.mockResolvedValue([]);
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
    render(<EditTextPanel docPath={DOC_PATH} pageIndex={0} />);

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
    render(<EditTextPanel docPath={DOC_PATH} pageIndex={0} />);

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
    render(<EditTextPanel docPath={DOC_PATH} pageIndex={0} />);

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
    mocks.pageIsImageCmd.mockResolvedValue({ status: "ok", data: false });
    mocks.listOcrBackends.mockResolvedValue([]);
    mocks.extractRunsCmd.mockResolvedValue({
      status: "ok",
      data: [
        { page: 0, text: "Hello", bbox: [0, 0, 10, 10], operator_index: 3, font: "H", font_size: 12 },
      ],
    });
  });

  async function editHelloToAhoj() {
    const user = userEvent.setup();
    render(<EditTextPanel docPath={DOC_PATH} pageIndex={0} />);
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

  it("the check for a scanned page reads the saved bytes again after a save over the same file", async () => {
    useDocuments.getState().setSavedPath(DOC_PATH, CHOSEN);
    mocks.replaceRunCmd.mockResolvedValue({ status: "ok", data: null });
    mocks.extractRunsCmd
      .mockResolvedValueOnce({
        status: "ok",
        data: [{ page: 0, text: "Hello", bbox: [0, 0, 10, 10], operator_index: 3, font: "H", font_size: 12 }],
      })
      .mockResolvedValue({ status: "ok", data: [] });
    mocks.pageIsImageCmd
      .mockResolvedValueOnce({ status: "ok", data: false })
      .mockResolvedValue({ status: "ok", data: true });

    await editHelloToAhoj();

    expect(await screen.findByText(i18n.t("common:ocr_action.message"))).toBeInTheDocument();
    expect(mocks.pageIsImageCmd).toHaveBeenLastCalledWith(CHOSEN, 0);
  });

  // A font with no such letters: the banner offers the redaction fallback,
  // and nothing is saved.
  it("edit_text_with_letters_that_the_font_lacks_offers_the_fallback_and_saves_nothing", async () => {
    mocks.replaceRunCmd.mockResolvedValue({
      status: "error",
      error: { key: "text_letters", data: { letters: "ř" } },
    });

    await editHelloToAhoj();

    const message = "The font of this text does not have these letters: ř. Use other letters.";
    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Use redaction replacement" }),
    ).toBeInTheDocument();
    expect(mocks.saveDocument).not.toHaveBeenCalled();
    expect(mocks.deleteWorkFiles).toHaveBeenCalledWith([WORK]);
    expect(useDocuments.getState().documents.get(DOC_PATH)?.savedPath).toBeUndefined();
  });
});
