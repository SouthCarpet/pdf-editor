// Plan 177 A4 part S: the new shapes in the real workspace, added with the
// button of the Annotations panel as a user does. Oracle: the plan ("a new
// shape shows on the page at once", "after a manual save the item shows once",
// "Undo takes it off the page", "one drag is one undo step"). Konva does not
// paint in jsdom, so its nodes are stubs that keep their handlers; the pictures
// of the shapes are SVG and are really there. The clicks on real Konva nodes
// were checked in a browser.
import { useLayoutEffect, type ReactNode } from "react";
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

interface DragEvent {
  target: { x: () => number; y: () => number; position: (at: { x: number; y: number }) => void };
}
interface KonvaNode {
  name?: string;
  children?: ReactNode;
  style?: { pointerEvents?: string };
  draggable?: boolean;
  fillEnabled?: boolean;
  hitStrokeWidth?: number;
  x?: number;
  y?: number;
  onClick?: () => void;
  onDragMove?: (event: DragEvent) => void;
  onDragEnd?: (event: DragEvent) => void;
}
/** The node under the pointer in the middle of a drag. */
const dragged = vi.hoisted(() => ({}) as { name?: string; event: DragEvent });

const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
/** The Konva nodes on the page now, by name, in the order of their paint. */
const nodes = vi.hoisted(() => new Map<string, KonvaNode>());
vi.mock("react-konva", () => {
  function Node(props: KonvaNode) {
    const { name, children } = props;
    useLayoutEffect(() => {
      if (name === undefined) return;
      nodes.set(name, props);
    });
    useLayoutEffect(
      () => () => {
        if (name === undefined) return;
        const last = nodes.get(name);
        nodes.delete(name);
        // Konva ends the drag of a node that it destroys.
        if (dragged.name === name) last?.onDragEnd?.(dragged.event);
      },
      [name],
    );
    return <div data-node={name}>{children}</div>;
  }
  const Stage = ({ children, style }: KonvaNode) => <div data-stage={style?.pointerEvents}>{children}</div>;
  return { Stage, Layer: Node, Group: Node, Rect: Node, Path: Node, Text: Node, Image: Node };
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

const nodeOf = (name: string): KonvaNode => {
  const node = nodes.get(name);
  if (node === undefined) throw new Error(`no node ${name} in ${[...nodes.keys()].join(", ")}`);
  return node;
};
const items = () => useAnnotations.getState().byDoc[doc] ?? [];
const steps = () => historyStore.getState().byDoc[doc]?.undo.map((entry) => entry.label) ?? [];
const selected = () => nodes.has("shape-outline");

/** Moves the pointer with the button down, ten pixels at a time. */
function dragTo(name: string, dx: number, dy: number): void {
  const { x = 0, y = 0, draggable } = nodeOf(name);
  if (!draggable) throw new Error(`${name} does not move`);
  dragged.name = name;
  const count = Math.max(1, Math.abs(dx), Math.abs(dy)) / 10;
  for (let step = 1; step <= Math.ceil(count); step += 1) {
    const part = step / Math.ceil(count);
    dragged.event = { target: { x: () => x + dx * part, y: () => y + dy * part, position: vi.fn() } };
    act(() => nodeOf(name).onDragMove?.(dragged.event));
  }
}
function drop(): void {
  const { name, event } = dragged;
  dragged.name = undefined;
  if (name !== undefined) act(() => nodeOf(name).onDragEnd?.(event));
}
function drag(name: string, dx: number, dy: number): void {
  dragTo(name, dx, dy);
  drop();
}
const select = (clientId: string) => act(() => nodeOf(`shape-${clientId}`).onClick?.());
const picture = (type: string) => document.querySelector(`[data-pending-shape="${type}"] path`)!.getAttribute("d");

beforeEach(async () => {
  nodes.clear();
  dragged.name = undefined;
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

  // Oracle: the plan, "The layer shows dash, line ends, the right icon".
  it("draws the dash, the line end, the opaque border and the icon that the user chose", async () => {
    const attributes = (type: string, name: string) =>
      [...document.querySelectorAll(`[data-pending-shape="${type}"] path`)].map((path) => path.getAttribute(name));
    useAnnotations.setState({
      byDoc: {
        [doc]: [
          shape("square", { border_style: "dotted", fill_color: [0, 0, 1, 0.4] }),
          shape("line", { style: "dashed" }),
          shape("ink"),
          shape("note"),
          shape("note", { icon: "check" }, "second"),
        ],
      },
    });
    await openWorkspace();
    expect(attributes("square", "stroke-dasharray")).toEqual([null, "1 2"]);
    expect(attributes("square", "opacity")).toEqual(["0.4", "1"]);
    expect(attributes("line", "stroke-dasharray")).toEqual(["3 3", null]);
    expect(attributes("ink", "stroke-linecap")).toEqual(["round"]);
    // A comment has a fill, an outline and its lines, a check has no lines.
    expect(new Set(attributes("note", "d")).size).toBe(3);
    expect(document.querySelector("[clip-path], clipPath")).toBeNull();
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

  it("a shape that comes during the save stays, and the saved one does not show twice", async () => {
    await openWorkspace();
    await addShape("Rectangle");
    fakeBridge.pickSavePath.mockResolvedValue("saved.pdf");
    const write = disk.commands.saveDocument.getMockImplementation()!;
    disk.commands.saveDocument.mockImplementationOnce((...args) => {
      useAnnotations.getState().add(doc, shape("circle"));
      return write(...args);
    });
    await act(async () => expect(await saveDocument(doc)).toEqual({ outcome: "saved" }));
    expect(await disk.contents("saved.pdf")).toEqual(["square"]);
    expect(shown()).toEqual(["circle"]);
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
    useAnnotations.setState({ byDoc: { [doc]: [shape("line", { page: 1 })] } });
    await openWorkspace();
    await addShape("Ink");
    expect(shown()).toEqual(["ink"]);
    act(() => useWorkspace.getState().setActivePage(1));
    expect(shown()).toEqual(["line"]);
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

describe("a shape on the page can change", () => {
  const RECT = shape("square", { fill_color: [1, 1, 1, 1] });

  async function openWith(...shapes: ReturnType<typeof shape>[]): Promise<void> {
    useAnnotations.setState({ byDoc: { [doc]: shapes } });
    await openWorkspace();
  }

  it.each(KINDS)("is selected at once after it is added: %s", async (button) => {
    await openWorkspace();
    await addShape(button);
    expect(selected()).toBe(true);
  });

  it("is selected with a click on it", async () => {
    await openWith(RECT);
    expect(selected()).toBe(false);
    select("square");
    expect(selected()).toBe(true);
  });

  it("the later of two shapes is above, and the box of the selected one is under both", async () => {
    await openWith(RECT, shape("circle"));
    select("square");
    const names = [...document.querySelectorAll("[data-pending-shape]")];
    expect(names.map((item) => item.getAttribute("data-pending-shape"))).toEqual(["square", "circle"]);
    expect([...nodes.keys()].filter((name) => name.startsWith("shape-")).sort()).toEqual([
      "shape-box",
      "shape-circle",
      "shape-outline",
      "shape-square",
    ]);
    select("circle");
    expect(nodeOf("shape-circle").draggable).toBe(true);
    expect(nodeOf("shape-square").draggable).toBe(false);
  });

  // Konva takes a click inside a closed path unless its fill is off, also when
  // it has no colour. Seen in the browser.
  it("the empty middle of an unfilled rectangle takes no click, its border does", async () => {
    await openWith(shape("square"), shape("circle"));
    expect(nodeOf("paint-square-0")).toMatchObject({ fillEnabled: false, hitStrokeWidth: 12 });
    expect(nodeOf("paint-circle-0").fillEnabled).toBe(true);
  });

  // The later node of a stage is on top and takes the click.
  it("lies under a text and an own field, and its handles lie over the text", async () => {
    const place = { page: 0, rect: [200, 300, 320, 340] };
    const text = { ...place, type: "free_text", contents: "x", style: { font_family: "Helvetica", size_pt: 12, color: [0, 0, 0] }, __clientId: "text" };
    const field = { ...place, type: "form_field", kind: "text", name: "Name", __clientId: "field" };
    await openWith(...([text, field] as unknown as ReturnType<typeof shape>[]), RECT);
    select("square");
    const order = [...document.querySelectorAll<HTMLElement>("[data-node]")].map((node) => node.dataset.node);
    const wanted = ["shape-box", "shape-square", "pending-value", "resize-left", "own-field-field"];
    expect(order.filter((name) => wanted.includes(name!))).toEqual(wanted);
  });

  it("one drag is one step of Undo and shows on its way", async () => {
    await openWith(RECT);
    select("square");
    const before = picture("square");
    dragTo("shape-square", 50, -20);
    expect(items()).toEqual([RECT]);
    expect(picture("square")).not.toBe(before);
    drop();
    expect(items()).toMatchObject([{ rect: [250, 320, 370, 360] }]);
    expect(steps()).toEqual(["move"]);

    act(() => historyStore.getState().undo(doc));
    expect(items()).toEqual([RECT]);
    expect(picture("square")).toBe(before);
    act(() => historyStore.getState().redo(doc));
    expect(items()).toMatchObject([{ rect: [250, 320, 370, 360] }]);
  });

  it("a selected shape moves from anywhere in its box", async () => {
    await openWith(shape("line"));
    select("line");
    drag("shape-box", 10, 0);
    expect(items()).toMatchObject([{ from: [210, 300], to: [330, 340] }]);
  });

  it("a drag that ends where it began is no step", async () => {
    await openWith(RECT);
    select("square");
    dragTo("shape-square", 50, 0);
    dragTo("shape-square", 0, 0);
    drop();
    const { x: start } = nodeOf("resize-left");
    dragTo("resize-left", 30, 0);
    dragged.event.target.x = () => start!;
    drop();
    expect(items()).toEqual([RECT]);
    expect(steps()).toEqual([]);
  });

  it("a handle resizes a rectangle, and an end of a line moves alone", async () => {
    await openWith(RECT, shape("line"));
    select("square");
    drag("resize-right", 30, 0);
    select("line");
    drag("resize-to", 0, -10);
    expect(items()).toMatchObject([{ rect: [200, 300, 350, 340] }, { from: [200, 300], to: [320, 350] }]);
    expect(steps()).toEqual(["resize", "resize"]);
  });

  it.each([0.25, 1, 4])("the handles have one size on the screen at zoom %d", async (zoom) => {
    useAnnotations.setState({ byDoc: { [doc]: [RECT] } });
    await openWorkspace({ zoom });
    select("square");
    expect(nodeOf("resize-left")).toMatchObject({ width: 9, height: 9 });
  });

  it.each([
    ["the page changes", () => useWorkspace.getState().setActivePage(1)],
    ["the tool changes", () => useWorkspace.setState({ activeTool: "organize" })],
    ["the sub-tool changes", () => useWorkspace.setState({ editSubTool: "text" })],
    ["the document closes", () => cleanup()],
  ])("a drag in which %s leaves the shape as it was", async (_name, change) => {
    await openWith(RECT);
    select("square");
    const before = picture("square");
    dragTo("shape-square", 50, 0);
    act(change);
    expect(items()).toEqual([RECT]);
    expect(steps()).toEqual([]);

    dragged.name = undefined;
    cleanup();
    await openWorkspace();
    expect(picture("square")).toBe(before);
  });

  it("a drag that a page change ended does not show when the page comes back", async () => {
    // The other page has a shape too, so the stage stays.
    await openWith(RECT, shape("circle", { page: 1 }));
    select("square");
    const before = picture("square");
    dragTo("shape-square", 50, 0);
    act(() => useWorkspace.getState().setActivePage(1));
    dragged.name = undefined;
    expect(steps()).toEqual([]);
    act(() => useWorkspace.getState().setActivePage(0));
    expect(picture("square")).toBe(before);
  });

  it("Delete takes the selected shape away, and Undo brings it back", async () => {
    await openWith(RECT, shape("circle"));
    select("square");
    await userEvent.keyboard("{Delete}");
    expect(items().map(({ type }) => type)).toEqual(["circle"]);
    expect(selected()).toBe(false);
    act(() => historyStore.getState().undo(doc));
    expect(shown()).toEqual(["square", "circle"]);
  });

  it("Delete and Escape in a text field do not touch the shape", async () => {
    await openWorkspace();
    await addShape("Note");
    await userEvent.click(screen.getByRole("textbox", { name: "Contents" }));
    await userEvent.keyboard("{Delete}{Backspace}{Escape}");
    expect(shown()).toEqual(["note"]);
    expect(selected()).toBe(true);
  });

  it("Delete does not take a shape away in a tool that shows no selection", async () => {
    await openWith(RECT);
    select("square");
    act(() => useWorkspace.setState({ activeTool: "organize" }));
    await userEvent.keyboard("{Delete}");
    expect(items()).toEqual([RECT]);
  });

  it("Escape clears the selection and the shape stays", async () => {
    await openWith(RECT);
    select("square");
    await userEvent.keyboard("{Escape}");
    expect(selected()).toBe(false);
    expect(items()).toEqual([RECT]);
  });

  it("Undo after the add clears the selection, and Redo does not bring it back", async () => {
    await openWorkspace();
    await addShape("Rectangle");
    act(() => historyStore.getState().undo(doc));
    expect(selected()).toBe(false);
    act(() => historyStore.getState().redo(doc));
    expect(shown()).toEqual(["square"]);
    expect(selected()).toBe(false);
  });

  it("a page change clears the outline", async () => {
    await openWith(RECT, shape("circle", { page: 1 }));
    select("square");
    act(() => useWorkspace.getState().setActivePage(1));
    expect(selected()).toBe(false);
  });

  it("the facing page of a book shows its shapes and does not select them", async () => {
    useAnnotations.setState({ byDoc: { [doc]: [shape("line", { page: 1 }), shape("circle", { page: 2 })] } });
    await openWorkspace({ book: true, page: 1 });
    await waitFor(() => expect(shown()).toEqual(["line", "circle"]));
    expect(nodes.has("shape-line")).toBe(true);
    expect(nodes.has("shape-circle")).toBe(false);
  });

  it("the preview in another tool takes no pointer events", async () => {
    await openWith(RECT);
    act(() => useWorkspace.setState({ activeTool: "organize" }));
    expect([...document.querySelectorAll<HTMLElement>("[data-stage]")].map((stage) => stage.dataset.stage)).toEqual(["none"]);
    expect(document.querySelector("svg:has([data-pending-shape])")).toHaveClass("pointer-events-none");
    expect(nodes.has("shape-square")).toBe(false);
  });
});
