// Plan 177 A6, call 19: "Organize uses the page area of the workspace for one
// grid with page numbers and one selection. The strip at the left and the page
// viewer are not shown beside it."
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { PDFDocumentProxy } from "pdfjs-dist";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";
import { useOrganizeStore } from "@/stores/organizeStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { Workspace } from "../Workspace";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/hooks/usePdfDocument", () => ({ usePdfDocument: () => null }));
vi.mock("../WorkspaceTopBar", () => ({ WorkspaceTopBar: () => <div /> }));
vi.mock("../PdfViewer", () => ({
  PdfViewer: ({ pageIndex }: { pageIndex: number }) => <div data-testid="page">{pageIndex + 1}</div>,
}));

const DOC = "A:\\docs\\contract.pdf";
const pdf = {
  numPages: 12,
  getPage: async () => ({
    getViewport: ({ scale }: { scale: number }) => ({
      width: 595 * scale,
      height: 842 * scale,
      scale,
      viewBox: [0, 0, 595, 842],
    }),
    getAnnotations: async () => [],
  }),
} as unknown as PDFDocumentProxy;

/** A window of 1440 x 900: each element that asks has room for all of it. */
const observed: Element[] = [];
const PAGES = "Pages of the document";

beforeEach(async () => {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1440);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(620);
  observed.length = 0;
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe(element: Element) {
        observed.push(element);
      }
      unobserve() {}
      disconnect() {}
    },
  );
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 12, dirty: false });
  useOrganizeStore.setState({ byDoc: {} });
  useWorkspace.setState({
    activeTool: "organize",
    activePage: 4,
    thumbnailStripCollapsed: false,
    zoomByDoc: {},
    bookModeByDoc: {},
  });
  await i18n.changeLanguage("en-GB");
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const show = async () => {
  render(<Workspace pdf={pdf} path={DOC} />);
  await act(async () => {});
};
const pages = () => screen.getAllByTestId("page").map((page) => Number(page.textContent));
const openTool = (tool: "extract" | "organize") => act(async () => useWorkspace.getState().setTool(tool));

it("organize_shows_each_page_once", async () => {
  await show();
  expect(pages().sort((a, b) => a - b)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
  expect(screen.queryByRole("navigation", { name: "Thumbnails" })).toBeNull();
  expect(screen.queryByRole("main")).toBeNull();
  expect(screen.queryByRole("complementary")).toBeNull();
});

it.each([false, true])("brings the strip back as it was (closed: %s) at the page of the work", async (isClosed) => {
  useWorkspace.setState({ thumbnailStripCollapsed: isClosed });
  await show();
  fireEvent.click(screen.getByRole("option", { name: "Page 9" }));
  await openTool("extract");
  const name = isClosed ? "Show pages" : "Hide pages";
  expect(screen.getByRole("button", { name })).toBeVisible();
  expect(useWorkspace.getState().activePage).toBe(8);
  expect(screen.getByRole("region", { name: PAGES })).toHaveTextContent("9");
});

it("keeps the staged plan over another tool", async () => {
  await show();
  fireEvent.click(screen.getByRole("option", { name: "Page 9" }));
  fireEvent.click(screen.getByRole("button", { name: "Rotate right" }));
  await openTool("extract");
  await openTool("organize");
  expect(screen.getByRole("option", { name: "Page 9, Turned right" })).toBeVisible();
  expect(screen.getByTestId("organize-changes")).toHaveTextContent("1 change waits");
});

it("changes no zoom and no Book view that nobody sees", async () => {
  await show();
  fireEvent.keyDown(screen.getByRole("listbox"), { key: "+", ctrlKey: true });
  fireEvent.keyDown(screen.getByRole("listbox"), { key: "2", ctrlKey: true });
  expect(useWorkspace.getState().zoomByDoc[DOC]).toBeUndefined();
  expect(useWorkspace.getState().bookModeByDoc[DOC]).toBeUndefined();
  await openTool("extract");
  fireEvent.keyDown(document.body, { key: "+", ctrlKey: true });
  expect(useWorkspace.getState().zoomByDoc[DOC]).toBeGreaterThan(1);
});

// The page area comes into the document only now: its size and the wheel with
// Ctrl must work as when the workspace starts with it.
it("measures the page area and takes the wheel after a start in Organize", async () => {
  await show();
  await openTool("extract");
  const main = screen.getByRole("region", { name: PAGES });
  expect(observed).toContain(main);
  const zoom = useWorkspace.getState().zoomByDoc[DOC] ?? 1;
  fireEvent.wheel(main, { ctrlKey: true, deltaY: -100 });
  expect(useWorkspace.getState().zoomByDoc[DOC]).toBeGreaterThan(zoom);
});
