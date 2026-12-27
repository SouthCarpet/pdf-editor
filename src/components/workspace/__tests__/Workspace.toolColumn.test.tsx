// Finding F6 of the check of plan 177 A5: with "Stamp and watermark" open the
// window scrolled behind the app. The native input of a check box has
// `position: absolute`, and the browser placed it in the document, because the
// column that scrolls had no position. jsdom has no layout, so this test asks
// for the rule of CSS (Positioned Layout 3, 2.1): an ancestor with a position
// stands between the input and the document, at or inside the scrolling column.
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { PDFDocumentProxy } from "pdfjs-dist";
import i18n from "@/i18n";
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
import { resetFakeBridge } from "@/test/fakeTauriBridge";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { Workspace } from "../Workspace";

vi.mock("../PdfViewer", () => ({ PdfViewer: () => <div /> }));
vi.mock("../ThumbnailStrip", () => ({ ThumbnailStrip: () => <div /> }));
vi.mock("../WorkspaceTopBar", () => ({ WorkspaceTopBar: () => <div /> }));
vi.mock("@/hooks/usePdfDocument", () => ({ usePdfDocument: () => null }));

const DOC = "A:\\docs\\contract.pdf";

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

beforeEach(async () => {
  resetFakeBridge();
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
  useWorkspace.setState({ activeTool: "crop", activePage: 0 });
  await i18n.changeLanguage("en-GB");
});

afterEach(cleanup);

it("the_column_of_the_tool_panels_holds_what_is_placed_absolutely_in_it", () => {
  render(<Workspace pdf={pdf} path={DOC} />);

  const column = screen.getByRole("button", { name: "Apply crop" }).closest("aside");

  expect(column).toHaveClass("overflow-auto", "relative");
});
