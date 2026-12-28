import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { historyStore } from "@/stores/historyStore";
import { hasPanelDraft } from "@/hooks/usePanelDraft";
import { workingSource } from "@/lib/documentFiles";
import { useDocuments } from "@/stores/documentStore";
import { CropPanel, type CropRect } from "../CropPanel";
import { CROP_PREVIEW_BOX, cropPreviewClip, presetA4, presetFullPage } from "../cropModel";

const DOC = "A:\\docs\\crop.pdf";
const PAGE = { width: 400, height: 600 };
const INITIAL: CropRect = { x: 20, y: 20, width: 360, height: 560 };

function PageHarness({
  page,
  rect: initial,
}: {
  page: { width: number; height: number };
  rect: CropRect;
}) {
  const [rect, setRect] = useState<CropRect>(initial);
  return (
    <CropPanel
      docPath={DOC}
      pageWidth={page.width}
      pageHeight={page.height}
      rect={rect}
      onRectChange={(next) => setRect(next)}
    />
  );
}

const mocks = vi.hoisted(() => ({
  save: vi.fn(),
  cropPdfCmd: vi.fn(),
  workFilePath: vi.fn(),
  deleteWorkFiles: vi.fn(),
  loadPdf: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: (...args: unknown[]) => mocks.save(...args),
}));
vi.mock("@/bindings", () => ({
  commands: {
    cropPdfCmd: (...args: unknown[]) => mocks.cropPdfCmd(...args),
    workFilePath: (...args: unknown[]) => mocks.workFilePath(...args),
    deleteWorkFiles: (...args: unknown[]) => mocks.deleteWorkFiles(...args),
  },
}));
vi.mock("@/hooks/usePdfDocument", () => ({
  usePdfDocument: (...args: [string | null, ...unknown[]]) => {
    mocks.loadPdf(...args);
    return args[0] ? { pdf: { numPages: 1 }, numPages: 1 } : null;
  },
}));

const SAVED = "A:\\docs\\crop.saved.pdf";
const PROBE = "C:\\work\\crop-probe-1.pdf";
vi.mock("../../PdfViewer", () => ({
  PdfViewer: () => <div data-testid="crop-preview-page" />,
}));

function Harness() {
  const [rect, setRect] = useState<CropRect>(INITIAL);
  return (
    <CropPanel
      docPath={DOC}
      pageWidth={PAGE.width}
      pageHeight={PAGE.height}
      rect={rect}
      onRectChange={(next) => setRect(next)}
    />
  );
}

describe("CropPanel", () => {
  beforeEach(async () => {
    historyStore.setState({ byDoc: {} });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
    mocks.save.mockReset();
    mocks.cropPdfCmd.mockReset();
    mocks.loadPdf.mockReset();
    mocks.workFilePath.mockReset();
    mocks.workFilePath.mockResolvedValue({ status: "ok", data: PROBE });
    mocks.deleteWorkFiles.mockReset();
    mocks.deleteWorkFiles.mockResolvedValue({ status: "ok", data: null });
    await i18n.changeLanguage("en-GB");
  });

  // Plan 177 A3 P4: the timed save waits for a crop that is not applied. The
  // rectangle that the panel sets itself is no draft.
  it("holds a draft from a change of the crop until its undo", async () => {
    render(<PageHarness page={PAGE} rect={{ x: 0, y: 0, width: 0, height: 0 }} />);
    expect(hasPanelDraft(DOC)).toBe(false);
    await userEvent.click(screen.getByRole("button", { name: "Full page" }));
    expect(hasPanelDraft(DOC)).toBe(true);
    act(() => historyStore.getState().undo(DOC));
    expect(hasPanelDraft(DOC)).toBe(false);
  });

  // Fix round 1, finding 4: a save over the shown file keeps its path and
  // writes new bytes, so the preview loads the file again.
  it("the preview reads the shown file again after a save over the same file", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole("checkbox", { name: "Preview" }));
    expect(mocks.loadPdf).toHaveBeenLastCalledWith(DOC, DOC, 0, workingSource);

    act(() => useDocuments.getState().setSavedPath(DOC, DOC));

    expect(mocks.loadPdf).toHaveBeenLastCalledWith(DOC, DOC, 1, workingSource);
  });

  // After a save as, the tab shows the saved file: the crop works on it.
  it("crops and auto-detects on the shown file after a save as", async () => {
    const user = userEvent.setup();
    useDocuments.getState().setSavedPath(DOC, SAVED);
    mocks.save.mockResolvedValue("A:\\docs\\out.cropped.pdf");
    mocks.cropPdfCmd.mockResolvedValue({ status: "ok", data: { bbox_applied: [0, 0, 1, 1] } });
    render(<Harness />);

    await user.click(screen.getByRole("button", { name: "Apply crop" }));
    await user.click(screen.getByRole("button", { name: "Auto-detect" }));

    const inputs = mocks.cropPdfCmd.mock.calls.map(([args]) => (args as { input: string }).input);
    expect(inputs).toEqual([SAVED, SAVED]);
  });

  // Fix round 1, finding 1: the auto-detect run writes its cropped copy into
  // the app work folder, never next to the user's file, and deletes it.
  it("auto-detect writes its probe into the work folder and deletes it", async () => {
    const user = userEvent.setup();
    mocks.cropPdfCmd.mockResolvedValue({ status: "ok", data: { bbox_applied: [0, 0, 1, 1] } });
    render(<Harness />);

    await user.click(screen.getByRole("button", { name: "Auto-detect" }));

    expect(mocks.cropPdfCmd).toHaveBeenCalledWith(
      expect.objectContaining({ input: DOC, output: PROBE, options: expect.objectContaining({ auto_detect: true }) }),
    );
    expect(mocks.deleteWorkFiles).toHaveBeenCalledWith([PROBE]);
  });

  // Fix round 2, finding 1 (a caller that awaits a cleanup promise).
  // Behaviour: the detected box is applied whatever the cleanup of the
  // probe does. Input: the detect command gives a box; the cleanup call
  // rejects. Expected: the box change is in the history, and no error shows.
  it("auto-detect applies the detected box when the probe cleanup rejects", async () => {
    const user = userEvent.setup();
    mocks.cropPdfCmd.mockResolvedValue({ status: "ok", data: { bbox_applied: [10, 20, 300, 400] } });
    mocks.deleteWorkFiles.mockRejectedValue(new Error("ipc closed"));
    render(<Harness />);

    await user.click(screen.getByRole("button", { name: "Auto-detect" }));

    expect(historyStore.getState().byDoc[DOC].undo).toHaveLength(1);
    expect(screen.queryByText(/ipc closed/)).not.toBeInTheDocument();
  });

  it("pushes crop history when a preset is applied", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole("button", { name: "A4" }));
    expect(historyStore.getState().byDoc[DOC].undo).toHaveLength(1);
    expect(historyStore.getState().byDoc[DOC].undo[0].label).toBe("crop");
    const a4 = presetA4(PAGE);
    expect(a4.width).toBeGreaterThan(0);
  });

  it("clears history after a successful Apply (T2.2)", async () => {
    const user = userEvent.setup();
    mocks.save.mockResolvedValue("A:\\docs\\out.cropped.pdf");
    mocks.cropPdfCmd.mockResolvedValue({ status: "ok", data: { bbox_applied: [0, 0, 1, 1] } });
    render(<Harness />);
    await user.click(screen.getByRole("button", { name: "A4" }));
    expect(historyStore.getState().canUndo(DOC)).toBe(true);
    await user.click(screen.getByRole("button", { name: "Apply crop" }));
    expect(historyStore.getState().canUndo(DOC)).toBe(false);
  });

  it("sends real PDF points to crop_pdf_cmd, not on-screen pixels (F1 regression)", async () => {
    // Workspace now always gives CropPanel `basePageSize` (PDF points),
    // never the zoom-scaled render size. A 612x792 page rendered at
    // zoom 1.5 is 918x1188 on screen, but the panel only ever sees
    // 612x792, so a full-page crop must send exactly that, regardless of
    // what zoom the overlay happened to be drawn at.
    const user = userEvent.setup();
    mocks.save.mockResolvedValue("A:\\docs\\points.cropped.pdf");
    mocks.cropPdfCmd.mockResolvedValue({
      status: "ok",
      data: { bbox_applied: [0, 0, 612, 792] },
    });
    const page = { width: 612, height: 792 };
    render(<PageHarness page={page} rect={presetFullPage(page)} />);
    await user.click(screen.getByRole("button", { name: "Apply crop" }));
    expect(mocks.cropPdfCmd).toHaveBeenCalledWith(
      expect.objectContaining({ options: expect.objectContaining({ bbox: [0, 0, 612, 792] }) }),
    );
  });

  it("clips the live preview to the crop rectangle in the fit box", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole("checkbox", { name: "Preview" }));
    const preview = screen.getByTestId("crop-preview");
    const clip = cropPreviewClip(INITIAL, PAGE, CROP_PREVIEW_BOX);
    expect(preview).toHaveStyle({
      clipPath: `inset(${clip.inset.top}px ${clip.inset.right}px ${clip.inset.bottom}px ${clip.inset.left}px)`,
    });
    expect(screen.getByTestId("crop-preview-page")).toBeInTheDocument();
  });
});
