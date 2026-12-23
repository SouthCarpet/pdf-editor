// Plan 177 A1, task 3 (spec 6.8): after a save the tab shows the saved file.
// The OCR word list, and so the word ids that an OCR edit sends, must come
// from that file, and must be read again after each save.
import { act, render } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { commands } from "@/bindings";
import i18n from "@/i18n";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { Workspace } from "../Workspace";

vi.mock("@/bindings", () => ({
  commands: {
    listOcrPageWordsCmd: vi.fn(),
    readFormFieldsCmd: vi.fn().mockResolvedValue({ status: "ok", data: [] }),
    autosavePut: vi.fn().mockResolvedValue(null),
  },
}));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
// Canvas rendering belongs to the real-app capture.
vi.mock("../PdfViewer", () => ({ PdfViewer: () => <div /> }));
vi.mock("../ThumbnailStrip", () => ({ ThumbnailStrip: () => <div /> }));
vi.mock("../WorkspaceTopBar", () => ({ WorkspaceTopBar: () => <div /> }));
vi.mock("@/hooks/usePdfDocument", () => ({ usePdfDocument: () => null }));

const DOC = "A:\\docs\\scan.pdf";
const SAVED = "A:\\docs\\scan.ocr-edited.pdf";

const pdf = {
  numPages: 1,
  getPage: async () => ({
    getViewport: ({ scale }: { scale: number }) => ({
      width: 612 * scale,
      height: 792 * scale,
      scale,
      viewBox: [0, 0, 612, 792],
    }),
    getAnnotations: async () => [],
  }),
} as unknown as PDFDocumentProxy;

function listedPaths(): string[] {
  return vi.mocked(commands.listOcrPageWordsCmd).mock.calls.map(([path]) => path);
}

beforeEach(async () => {
  vi.mocked(commands.listOcrPageWordsCmd).mockReset();
  vi.mocked(commands.listOcrPageWordsCmd).mockResolvedValue({
    status: "ok",
    data: { words: [], layer_identified: true, notice: null },
  } as Awaited<ReturnType<typeof commands.listOcrPageWordsCmd>>);
  useAnnotations.setState({ byDoc: {} });
  historyStore.setState({ byDoc: {} });
  useFormDrafts.setState({ byDoc: {} });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
  useWorkspace.setState({
    activeTool: "ocr",
    activePage: 0,
    zoomByDoc: { [DOC]: 1 },
    zoomModeByDoc: { [DOC]: "custom" },
    bookModeByDoc: {},
  });
  await i18n.changeLanguage("en-GB");
});

it("ocr_words_come_from_the_open_file_before_a_save", async () => {
  render(<Workspace pdf={pdf} path={DOC} />);

  await vi.waitFor(() => expect(listedPaths()).toEqual([DOC]));
});

it("ocr_words_come_from_the_saved_file_and_are_read_again_after_each_save", async () => {
  render(<Workspace pdf={pdf} path={DOC} />);
  await vi.waitFor(() => expect(listedPaths()).toEqual([DOC]));

  act(() => useDocuments.getState().setSavedPath(DOC, SAVED));
  await vi.waitFor(() => expect(listedPaths()).toEqual([DOC, SAVED]));

  // A second save to the same path changes the file, not the path.
  act(() => useDocuments.getState().setSavedPath(DOC, SAVED));
  await vi.waitFor(() => expect(listedPaths()).toEqual([DOC, SAVED, SAVED]));
});
