// Plan 177 A6 part O, controller call 20: the list of the fields and the page
// are one thing, both ways. The real workspace runs with the real panel. Konva
// does not paint in jsdom, so its nodes keep their handlers and a test clicks a
// node by its name; the clicks on real nodes were checked in a browser.
import { useLayoutEffect, type ReactNode } from "react";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { PDFDocumentProxy } from "pdfjs-dist";
import i18n from "@/i18n";
import type { FormField } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";
import { useWorkspace } from "@/stores/workspaceStore";

interface KonvaNode {
  name?: string;
  children?: ReactNode;
  x?: number;
  y?: number;
  width?: number;
  height?: number;
  onClick?: () => void;
}
const commandFakes = vi.hoisted(() => ({}) as Record<string, unknown>);
vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
/** Each Konva node that has a name, in the order of the paint. */
const nodes = vi.hoisted(() => new Set<{ current: KonvaNode }>());
vi.mock("react-konva", () => {
  function Node(props: KonvaNode) {
    useLayoutEffect(() => {
      const node = { current: props };
      nodes.add(node);
      return () => void nodes.delete(node);
    });
    return <>{props.children}</>;
  }
  return { Stage: Node, Layer: Node, Group: Node, Rect: Node, Path: Node, Text: Node, Image: Node };
});
vi.mock("../PdfViewer", () => ({ PdfViewer: ({ pageIndex }: { pageIndex: number }) => <canvas data-page={pageIndex} /> }));
vi.mock("../ThumbnailStrip", () => ({ ThumbnailStrip: () => <div /> }));
vi.mock("@/hooks/usePdfDocument", () => ({ usePdfDocument: () => null }));
vi.mock("../WorkspaceTopBar", () => ({ WorkspaceTopBar: () => <div /> }));

import { resetFakeBridge } from "@/test/fakeTauriBridge";
import { formField } from "@/test/formField";
import { pageViewport } from "@/test/pageViewport";
import { stubResizeObserver } from "@/test/resizeObserver";
import { Workspace } from "../Workspace";

const DOC = "A:/tmp/177/form.pdf";
let scrolledTo: Element[] = [];

/** Each page is 612 x 792 points. `turn` is the turn in the file. */
function pdfOf(turn: 0 | 90 = 0): PDFDocumentProxy {
  return {
    numPages: 3,
    getPage: async () => ({
      getViewport: ({ scale }: { scale: number }) => pageViewport({ turn, scale }),
      getAnnotations: async () => [],
    }),
  } as unknown as PDFDocumentProxy;
}

interface View {
  turn?: 0 | 90;
  zoom?: number;
  book?: boolean;
  page?: number;
}

async function openForm(fields: FormField[], { turn = 0, zoom = 1, book = false, page = 0 }: View = {}) {
  commandFakes.readFormFieldsCmd = vi.fn(async () => ({ status: "ok", data: fields }));
  useWorkspace.setState({
    activeTool: "edit",
    editSubTool: "forms",
    activePage: page,
    zoomByDoc: { [DOC]: zoom },
    zoomModeByDoc: { [DOC]: "custom" },
    bookModeByDoc: { [DOC]: book },
  });
  render(<Workspace pdf={pdfOf(turn)} path={DOC} />);
  await screen.findAllByRole("listitem");
}

const targets = (fieldId: string) =>
  [...nodes].map(({ current }) => current).filter(({ name }) => name === `form-field-${fieldId}`);
async function clickOnPage(fieldId: string): Promise<void> {
  await waitFor(() => expect(targets(fieldId)).not.toHaveLength(0));
  act(() => targets(fieldId)[0].onClick?.());
}
const row = (fieldId: string) => document.querySelector<HTMLElement>(`[data-field-row="${fieldId}"]`)!;
const selectedRows = () =>
  [...document.querySelectorAll("[data-field-row]")]
    .filter((item) => within(item as HTMLElement).queryByRole("button", { pressed: true }))
    .map((item) => item.getAttribute("data-field-row"));
const marks = () =>
  [...document.querySelectorAll<HTMLElement>("[data-selected-field]")].map(({ style }) =>
    [style.left, style.top, style.width, style.height].map(parseFloat),
  );

beforeEach(async () => {
  nodes.clear();
  scrolledTo = [];
  Element.prototype.scrollIntoView = function (this: Element) {
    scrolledTo.push(this);
  };
  stubResizeObserver();
  resetFakeBridge();
  await i18n.changeLanguage("en-GB");
  useAnnotations.setState({ byDoc: {}, mode: "highlight" });
  historyStore.setState({ byDoc: {} });
  useFormDrafts.setState({ byDoc: {} });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 3, dirty: false });
  Object.assign(commandFakes, {
    listOcrPageWordsCmd: vi.fn(async () => ({ status: "ok", data: { words: [], layer_identified: false } })),
    autosavePut: vi.fn(async () => ({ status: "ok", data: null })),
    signatureState: vi.fn(async () => ({ status: "ok", data: null })),
  });
});
afterEach(() => Reflect.deleteProperty(Element.prototype, "scrollIntoView"));

// Two fields with one name: only the id says which one the user clicked.
const FIRST = formField({ id: "1:0", name: "Name", value: "one" });
const SECOND = formField({ id: "2:0", name: "Name", value: "two", rect: [100, 500, 240, 522] });

it("form_field_click_selects_row", async () => {
  await openForm([FIRST, SECOND]);

  await clickOnPage("2:0");

  expect(selectedRows()).toEqual(["2:0"]);
  expect(scrolledTo).toEqual([row("2:0")]);
  expect(within(row("2:0")).getByRole("textbox")).toHaveFocus();
  // 792 - 522 = 270: the frame is around the second field.
  expect(marks()).toEqual([[100, 270, 140, 22]]);
  expect(useAnnotations.getState().byDoc[DOC] ?? []).toEqual([]);
});

it("a click on the same field again takes the focus back to its value", async () => {
  await openForm([FIRST, SECOND]);
  await clickOnPage("1:0");
  await userEvent.click(screen.getByRole("heading", { name: "Own fields" }));
  expect(within(row("1:0")).getByRole("textbox")).not.toHaveFocus();

  await clickOnPage("1:0");

  expect(within(row("1:0")).getByRole("textbox")).toHaveFocus();
});

it("a click on a row shows the page of the field and marks the field", async () => {
  await openForm([FIRST, formField({ id: "3:0", name: "Date", page_index: 2 })]);

  await userEvent.click(screen.getByRole("button", { name: "Date Page 3" }));

  expect(useWorkspace.getState().activePage).toBe(2);
  await waitFor(() => expect(marks()).toEqual([[100, 170, 140, 22]]));
  expect(scrolledTo.at(-1)).toHaveAttribute("data-selected-field");
  expect(selectedRows()).toEqual(["3:0"]);
});

it("the focus in a row marks its field and does not turn the page", async () => {
  await openForm([FIRST, formField({ id: "3:0", name: "Date", page_index: 2 })]);

  act(() => within(row("3:0")).getByRole("textbox").focus());

  expect(selectedRows()).toEqual(["3:0"]);
  expect(useWorkspace.getState().activePage).toBe(0);
});

it("one field with boxes on two pages has one row, and each box selects it", async () => {
  const twice = formField({
    id: "4:0",
    name: "Total",
    boxes: [
      { page_index: 0, rect: [100, 600, 240, 622] },
      { page_index: 0, rect: [100, 300, 240, 322] },
      { page_index: 1, rect: [100, 200, 240, 222] },
    ],
  });
  await openForm([twice]);
  expect(screen.getByRole("button", { name: "Total Pages 1, 2" })).toBeInTheDocument();
  await waitFor(() => expect(targets("4:0")).toHaveLength(2));

  act(() => targets("4:0")[1].onClick?.());

  expect(selectedRows()).toEqual(["4:0"]);
  expect(marks()).toHaveLength(2);

  // The field is on this page too, so its row leaves the page as it is.
  act(() => useWorkspace.setState({ activePage: 1 }));
  await userEvent.click(screen.getByRole("button", { name: "Total Pages 1, 2" }));
  expect(useWorkspace.getState().activePage).toBe(1);
});

it.each([
  ["at 100 %", {}, [100, 170, 140, 22]],
  ["at 400 %", { zoom: 4 }, [400, 680, 560, 88]],
  // A quarter turn to the right: the left edge of the paper is on top.
  ["on a turned page", { turn: 90 }, [600, 100, 22, 140]],
  ["in Book view", { book: true, page: 1 }, [100, 170, 140, 22]],
] as const)("the target and the frame are on the field %s", async (_name, view, expected) => {
  await openForm([{ ...FIRST, boxes: [{ ...FIRST.boxes[0], page_index: "page" in view ? 1 : 0 }] }], view);
  await clickOnPage("1:0");

  const [{ x, y, width, height }] = targets("1:0");
  expect([x, y, width, height]).toEqual(expected);
  expect(marks()).toEqual([expected]);
});

it("a click on a field of the other page of the pair selects it", async () => {
  await openForm([formField({ id: "3:0", name: "Date", page_index: 2 })], { book: true, page: 1 });
  const other = await waitFor(() => document.querySelector('canvas[data-page="2"]')!);

  fireEvent.click(other, { clientX: 150, clientY: 180 });

  expect(useWorkspace.getState().activePage).toBe(2);
  expect(selectedRows()).toEqual(["3:0"]);
});

it("a click while an own field is being placed selects no field", async () => {
  await openForm([FIRST]);
  await waitFor(() => expect(targets("1:0")).toHaveLength(1));

  await userEvent.click(screen.getByRole("button", { name: "Text field" }));

  expect(targets("1:0")).toEqual([]);
  expect([...nodes].some(({ current }) => current.name === "own-field-placement")).toBe(true);
});

it("a click on the other page of the pair puts the own field there", async () => {
  await openForm([formField({ id: "3:0", name: "Date", page_index: 2 })], { book: true, page: 1 });
  const other = await waitFor(() => document.querySelector('canvas[data-page="2"]')!);
  await userEvent.click(screen.getByRole("button", { name: "Text field" }));

  fireEvent.click(other, { clientX: 150, clientY: 180 });

  expect(useWorkspace.getState().activePage).toBe(2);
  // The click is the top left corner, and a new text field is 140 x 22 points.
  const items = useAnnotations.getState().byDoc[DOC];
  expect(items).toMatchObject([
    { type: "form_field", kind: "text", page: 2, rect: [150, 590, 290, 612] },
  ]);
  expect(selectedRows()).toEqual([items[0].__clientId]);
  expect(screen.getByRole("button", { name: "Text field" })).toHaveAttribute("aria-pressed", "false");
});

it("a turn of the page ends the placement and keeps the list and its values", async () => {
  await openForm([FIRST]);
  await userEvent.type(within(row("1:0")).getByRole("textbox"), "!");
  await userEvent.click(screen.getByRole("button", { name: "Text field" }));

  act(() => useWorkspace.setState({ activePage: 1 }));

  expect(screen.queryByText(/Press Escape to cancel/)).toBeNull();
  expect(within(row("1:0")).getByRole("textbox")).toHaveValue("one!");
  expect(commandFakes.readFormFieldsCmd).toHaveBeenCalledTimes(1);
});

it("the other tools have no target on a field", async () => {
  await openForm([FIRST]);
  await clickOnPage("1:0");

  await userEvent.click(screen.getByRole("button", { name: "Annotations" }));

  expect(targets("1:0")).toEqual([]);
  expect(marks()).toEqual([]);
});

it("a new own field and a field of the form are never selected together", async () => {
  useAnnotations.getState().add(DOC, {
    type: "form_field", page: 0, rect: [300, 600, 440, 622],
    name: "New", kind: "text", multiline: false, font_size: 12,
  });
  await openForm([FIRST]);
  await clickOnPage("1:0");

  await userEvent.click(screen.getByRole("button", { name: "New Page 1" }));
  expect(selectedRows()).toEqual([useAnnotations.getState().byDoc[DOC][0].__clientId]);
  expect(marks()).toEqual([]);

  await clickOnPage("1:0");
  expect(selectedRows()).toEqual(["1:0"]);
  expect(screen.queryByRole("textbox", { name: "Field name" })).toBeNull();
});

// Plan 177 A6, call 21: Tab from the page did nothing at all.
it("Tab from the page goes to the first control of the window", async () => {
  await openForm([FIRST]);
  expect(document.body).toHaveFocus();
  await userEvent.tab();
  expect(document.body).not.toHaveFocus();
});
