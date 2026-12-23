import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";
import { hasPanelDraft } from "@/hooks/usePanelDraft";
import { OcrEditPanel } from "../OcrEditPanel";

const mocks = vi.hoisted(() => ({
  editOcrPageWordsCmd: vi.fn(),
  workFilePath: vi.fn(),
  deleteWorkFiles: vi.fn(),
  saveDocument: vi.fn(),
  clearSelection: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    editOcrPageWordsCmd: mocks.editOcrPageWordsCmd,
    workFilePath: mocks.workFilePath,
    deleteWorkFiles: mocks.deleteWorkFiles,
    saveDocument: mocks.saveDocument,
  },
}));

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";

const CHOSEN = "D:\\output\\scan.ocr-edited.pdf";
const WORK = "C:\\Users\\me\\AppData\\Roaming\\PdfEditor\\PdfEditor\\data\\work\\ocr-edited-1.pdf";

describe("OcrEditPanel", () => {
  beforeEach(async () => {
    vi.clearAllMocks();
    resetFakeBridge();
    await i18n.changeLanguage("en-GB");
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
    mocks.workFilePath.mockResolvedValue({ status: "ok", data: WORK });
    mocks.deleteWorkFiles.mockResolvedValue({ status: "ok", data: null });
    mocks.saveDocument.mockResolvedValue({ status: "ok", data: null });
  });

  // Plan 177 A3 P4: the timed save waits for marked words.
  it("holds a draft while words are marked and the panel is open", () => {
    const panel = (marked: number[]) => (
      <OcrEditPanel
        docPath={"D:\\input\\scan.pdf"}
        pageIndex={0}
        words={[]}
        selectedIds={new Set(marked)}
        loading={false}
        layerNotice={null}
        onClearSelection={mocks.clearSelection}
      />
    );
    const view = render(panel([]));
    expect(hasPanelDraft("D:\\input\\scan.pdf")).toBe(false);
    view.rerender(panel([2]));
    expect(hasPanelDraft("D:\\input\\scan.pdf")).toBe(true);
    view.unmount();
    expect(hasPanelDraft("D:\\input\\scan.pdf")).toBe(false);
  });

  it("sends selected OCR word ids for erase", async () => {
    const user = userEvent.setup();
    mocks.editOcrPageWordsCmd.mockResolvedValue({
      status: "ok",
      data: {
        output_path: "D:\\output\\scan.ocr-edited.pdf",
        removed_word_ids: [2, 3],
        skipped_word_ids: [],
        cache_invalidated: true,
      },
    });
    render(
      <OcrEditPanel
        docPath={"D:\\input\\scan.pdf"}
        pageIndex={4}
        words={[]}
        selectedIds={new Set([2, 3])}
        loading={false}
        layerNotice={null}
        onClearSelection={mocks.clearSelection}
      />
    );

    await user.click(screen.getByRole("button", { name: "Erase selected words" }));

    await waitFor(() =>
      expect(mocks.editOcrPageWordsCmd).toHaveBeenCalledWith({
        input: "D:\\input\\scan.pdf",
        output: WORK,
        page_index: 4,
        word_ids: [2, 3],
        replacement: null,
      })
    );
    expect(
      await screen.findByText(/matching invisible OCR spans were removed/i)
    ).toBeInTheDocument();
    expect(mocks.saveDocument).toHaveBeenCalledWith(WORK, CHOSEN, null);
    expect(mocks.clearSelection).toHaveBeenCalled();
  });

  // Spec 6.8: after a save the tab shows the saved file, so a second OCR
  // edit starts from it and keeps the first edit.
  it("ocr_edit_starts_from_the_saved_file", async () => {
    useDocuments.getState().add({ id: "D:\\input\\scan.pdf", path: "D:\\input\\scan.pdf", pageCount: 5, dirty: false });
    useDocuments.getState().setSavedPath("D:\\input\\scan.pdf", "D:\\output\\scan.ocr-edited.pdf");
    mocks.editOcrPageWordsCmd.mockResolvedValue({
      status: "ok",
      data: { output_path: WORK, removed_word_ids: [5], skipped_word_ids: [], cache_invalidated: true },
    });
    const user = userEvent.setup();
    render(
      <OcrEditPanel
        docPath={"D:\\input\\scan.pdf"}
        pageIndex={0}
        words={[]}
        selectedIds={new Set([5])}
        loading={false}
        layerNotice={null}
        onClearSelection={mocks.clearSelection}
      />
    );

    await user.click(screen.getByRole("button", { name: "Erase selected words" }));

    await waitFor(() => expect(mocks.editOcrPageWordsCmd).toHaveBeenCalled());
    expect(mocks.editOcrPageWordsCmd.mock.calls[0]?.[0]).toMatchObject({
      input: "D:\\output\\scan.ocr-edited.pdf",
    });
  });

  // Review focus 1: Rust refuses the save because the chosen file is open
  // in another program; the panel says so in words.
  it("ocr_edit_names_a_locked_target", async () => {
    mocks.editOcrPageWordsCmd.mockResolvedValue({
      status: "ok",
      data: { output_path: WORK, removed_word_ids: [2], skipped_word_ids: [], cache_invalidated: true },
    });
    mocks.saveDocument.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    const user = userEvent.setup();
    render(
      <OcrEditPanel
        docPath={"D:\\input\\scan.pdf"}
        pageIndex={0}
        words={[]}
        selectedIds={new Set([2])}
        loading={false}
        layerNotice={null}
        onClearSelection={mocks.clearSelection}
      />
    );

    await user.click(screen.getByRole("button", { name: "Erase selected words" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The file is open in another program. Close it there, then try again.",
    );
    expect(mocks.clearSelection).not.toHaveBeenCalled();
    expect(mocks.deleteWorkFiles).toHaveBeenCalledWith([WORK]);
  });

  it("reports the patch-only fallback honestly", async () => {
    const user = userEvent.setup();
    mocks.editOcrPageWordsCmd.mockResolvedValue({
      status: "ok",
      data: {
        output_path: "D:\\output\\scan.ocr-edited.pdf",
        removed_word_ids: [],
        skipped_word_ids: [7],
        cache_invalidated: true,
      },
    });
    render(
      <OcrEditPanel
        docPath={"D:\\input\\scan.pdf"}
        pageIndex={0}
        words={[]}
        selectedIds={new Set([7])}
        loading={false}
        layerNotice={null}
        onClearSelection={mocks.clearSelection}
      />
    );

    await user.click(screen.getByRole("button", { name: "Erase selected words" }));

    expect(await screen.findByText(/span removal was skipped/i)).toBeInTheDocument();
    expect(screen.getByText(/white patch was added/i)).toBeInTheDocument();
  });
});
