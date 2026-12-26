// Plan 177 A4 part S: the new shapes in the real workspace, added with the
// button of the Annotations panel as a user does. Oracle: the plan ("a new
// shape shows on the page at once", "after a manual save the item shows once",
// "Undo takes it off the page"). Konva does not paint in jsdom, so its nodes
// are stubs; the pictures of the shapes are SVG and are really there.
import type { ReactNode } from "react";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PDFDocumentProxy } from "pdfjs-dist";
import i18n from "@/i18n";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";
import { useWorkspace } from "@/stores/workspaceStore";

const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("react-konva", () => {
  const Parent = ({ children }: { children?: ReactNode }) => <>{children}</>;
  return { Stage: Parent, Layer: Parent, Group: Parent, Rect: () => null, Path: () => null, Text: () => null, Image: () => null };
});
vi.mock("../PdfViewer", () => ({ PdfViewer: ({ className }: { className?: string }) => <canvas className={className} /> }));
vi.mock("../ThumbnailStrip", () => ({ ThumbnailStrip: () => <div /> }));
vi.mock("@/hooks/usePdfDocument", () => ({ usePdfDocument: () => null }));
vi.mock("../WorkspaceTopBar", () => ({ WorkspaceTopBar: () => <div /> }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { pageViewport } from "@/test/pageViewport";
import { stubResizeObserver } from "@/test/resizeObserver";
import { shape } from "@/test/shapeFixtures";
import { FakeDisk } from "@/test/saveDisk";
import { saveDocument } from "@/lib/documentSave";
import { Workspace } from "../Workspace";

const VIEW_BOX = [100, 150, 500, 700];
const pdf = {
  numPages: 3,
  getPage: async () => ({
    getViewport: ({ scale }: { scale: number }) => pageViewport({ viewBox: VIEW_BOX, scale }),
    getAnnotations: async () => [],
  }),
} as unknown as PDFDocumentProxy;

/** The button of each kind in the panel, and the type in the file. */
const KINDS = [
  ["Highlight", "highlight"],
  ["Note", "note"],
  ["Rectangle", "square"],
  ["Ellipse", "circle"],
  ["Line / Arrow", "line"],
  ["Ink", "ink"],
] as const;

let disk: FakeDisk;
let doc: string;

/** The kinds of the shapes that the pages show now. */
const shown = () =>
  [...document.querySelectorAll<SVGElement>("[data-pending-shape]")].map((item) => item.dataset.pendingShape);

async function addShape(button: string): Promise<void> {
  await userEvent.click(screen.getByRole("button", { name: button }));
  await userEvent.click(await screen.findByRole("button", { name: /^Add to page/ }));
}

async function openWorkspace({ zoom = 1, book = false, page = 0 } = {}): Promise<void> {
  useWorkspace.setState({
    activeTool: "edit",
    editSubTool: "annotations",
    activePage: page,
    zoomByDoc: { [doc]: zoom },
    zoomModeByDoc: { [doc]: "custom" },
    bookModeByDoc: { [doc]: book },
  });
  render(<Workspace pdf={pdf} path={doc} />);
  await waitFor(() =>
    expect(document.querySelector<HTMLElement>("[data-pending-annotation-host]")?.style.width).toBe(`${400 * zoom}px`),
  );
}

beforeEach(async () => {
  stubResizeObserver();
  resetFakeBridge();
  await i18n.changeLanguage("en-GB");
  useAnnotations.setState({ byDoc: {}, mode: "highlight" });
  historyStore.setState({ byDoc: {} });
  useFormDrafts.setState({ byDoc: {} });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  disk = new FakeDisk();
  Object.assign(commandFakes, disk.commands, {
    listOcrPageWordsCmd: vi.fn(async () => ({ status: "ok", data: { words: [], layer_identified: false, notice: null } })),
    pageIsImageCmd: vi.fn(async () => ({ status: "ok", data: false })),
    extractRunsCmd: vi.fn(async () => ({ status: "ok", data: [] })),
  });
  doc = await disk.addPdf("page.pdf");
  useDocuments.getState().add({ id: doc, path: doc, pageCount: 3, dirty: false });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("a new shape on the page", () => {
  it.each(KINDS)("pending_item_shows_on_page_before_save: %s", async (button, type) => {
    await openWorkspace();
    expect(shown()).toEqual([]);
    await addShape(button);
    expect(shown()).toEqual([type]);
  });

  it("pending_item_shows_once_after_manual_save", async () => {
    await openWorkspace();
    await addShape("Rectangle");
    expect(shown()).toEqual(["square"]);
    fakeBridge.pickSavePath.mockResolvedValue("saved.pdf");
    await act(async () => expect(await saveDocument(doc)).toEqual({ outcome: "saved" }));

    // The page image has it now, so the layer must not draw it again.
    expect(await disk.contents("saved.pdf")).toEqual(["square"]);
    expect(shown()).toEqual([]);
  });

  it("undo_takes_the_shape_off_the_page", async () => {
    await openWorkspace();
    await addShape("Line / Arrow");
    act(() => historyStore.getState().undo(doc));
    expect(shown()).toEqual([]);
    act(() => historyStore.getState().redo(doc));
    expect(shown()).toEqual(["line"]);
  });

  it("n7_item_of_another_page_is_not_drawn", async () => {
    await openWorkspace();
    await addShape("Ink");
    act(() => useWorkspace.getState().setActivePage(1));
    expect(shown()).toEqual([]);
    act(() => useWorkspace.getState().setActivePage(0));
    expect(shown()).toEqual(["ink"]);
  });

  it.each(["text", "organize", "crop", "ocr"] as const)("stays on the page in the tool: %s", async (tool) => {
    await openWorkspace();
    await addShape("Ellipse");
    act(() =>
      useWorkspace.setState(tool === "text" ? { editSubTool: "text" } : { activeTool: tool }),
    );
    expect(shown()).toEqual(["circle"]);
  });

  it("shows on both pages of a book spread, each on its own page", async () => {
    useAnnotations.setState({
      byDoc: { [doc]: [shape("line", { page: 1 }), shape("circle", { page: 2 }), shape("ink")] },
    });
    await openWorkspace({ book: true, page: 1 });
    await waitFor(() => expect(shown()).toEqual(["line", "circle"]));
  });

  // A CSS border moves the image inside the canvas box, away from every
  // layer over it. Seen in the browser as a shift of one pixel.
  it("has a page canvas with no border, in view and facing", async () => {
    await openWorkspace({ book: true, page: 1 });
    await waitFor(() => expect(document.querySelectorAll("canvas")).toHaveLength(2));
    for (const canvas of document.querySelectorAll("canvas")) {
      expect([...canvas.classList].filter((name) => name.startsWith("border"))).toEqual([]);
    }
  });

  // The middle of the page, not of its picture on the screen: at 400 % a shape
  // was outside of the page before.
  it.each([1, 4])("lands in the middle of the page at zoom %d", async (zoom) => {
    await openWorkspace({ zoom });
    await addShape("Rectangle");
    const [item] = useAnnotations.getState().byDoc[doc];
    expect(item).toMatchObject({ type: "square", rect: [240, 405, 360, 445] });
  });
});
