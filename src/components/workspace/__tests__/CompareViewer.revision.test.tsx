// Plan 177 A1, fix round 2, finding 2: Compare shows two files by their
// paths. A save over one of them writes new bytes to the same path, so a
// pane must read its file again when the saved revision of that file
// changes. The hook `usePdfDocument` is the real one; the disk and PDF.js
// are fakes, and the fake page shows the bytes that the pane read.
import { act, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";

const disk = vi.hoisted(() => new Map<string, string>());

vi.mock("@tauri-apps/plugin-fs", () => ({
  readFile: async (path: string) => new TextEncoder().encode(disk.get(path)),
}));

vi.mock("pdfjs-dist", () => ({
  GlobalWorkerOptions: {},
  getDocument: ({ data }: { data: Uint8Array }) => ({
    promise: Promise.resolve({
      content: new TextDecoder().decode(data),
      numPages: 1,
      destroy: () => {},
    }),
  }),
}));

vi.mock("@/components/workspace/PdfViewer", () => ({
  PdfViewer: ({ pdf }: { pdf: { content: string } }) => <div>{pdf.content}</div>,
}));

import { CompareViewer } from "../CompareViewer";

const LEFT = "A:\\docs\\left.pdf";
const RIGHT = "A:\\docs\\right.pdf";

function openTab(path: string) {
  useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false });
}

/** A save: the new bytes go to `target` and the tab `docId` shows them. */
function saveOver(docId: string, target: string, bytes: string) {
  disk.set(target, bytes);
  act(() => useDocuments.getState().setSavedPath(docId, target));
}

function renderViewer(leftPath: string, rightPath: string) {
  render(
    <CompareViewer leftPath={leftPath} rightPath={rightPath} mode="visual" visualResult={null} />,
  );
}

describe("CompareViewer after a save", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en");
    disk.clear();
    useDocuments.setState({ documents: new Map(), activeDocId: null });
  });

  // Input: the left pane shows the file of an open tab; a save writes new
  // bytes to the same path. Expected: the left pane shows the new bytes and
  // the right pane keeps its page. Oracle: the text of the fake pages.
  it("shows the new bytes of the left document after a save over its path", async () => {
    disk.set(LEFT, "left, first bytes");
    disk.set(RIGHT, "right, first bytes");
    openTab(LEFT);
    renderViewer(LEFT, RIGHT);
    await screen.findByText("left, first bytes");

    saveOver(LEFT, LEFT, "left, second bytes");

    const viewer = screen.getByRole("region", { name: "Documents side by side" });
    expect(await within(viewer).findByText("left, second bytes")).toBeInTheDocument();
    expect(within(viewer).queryByText("left, first bytes")).not.toBeInTheDocument();
    expect(within(viewer).getByText("right, first bytes")).toBeInTheDocument();
  });

  // Input: the right pane shows the saved copy of a tab (its `savedPath`,
  // not its id); the tab is saved again to that copy. Expected: the right
  // pane shows the new bytes. Oracle: the text of the fake page.
  it("shows the new bytes of the right document after a second save to its saved copy", async () => {
    const savedCopy = "A:\\docs\\right.saved.pdf";
    disk.set(LEFT, "left, first bytes");
    openTab(RIGHT);
    saveOver(RIGHT, savedCopy, "copy, first bytes");
    renderViewer(LEFT, savedCopy);
    await screen.findByText("copy, first bytes");

    saveOver(RIGHT, savedCopy, "copy, second bytes");

    expect(await screen.findByText("copy, second bytes")).toBeInTheDocument();
    expect(screen.queryByText("copy, first bytes")).not.toBeInTheDocument();
  });

  // Input: the pane has the file with forward slashes and another letter
  // case; the tab has it with backslashes. On Windows both name one file.
  // Expected: the pane shows the new bytes after the save of the tab.
  it("knows a saved file by another spelling of its path", async () => {
    const otherSpelling = "a:/docs/LEFT.pdf";
    disk.set(otherSpelling, "left, first bytes");
    disk.set(RIGHT, "right, first bytes");
    openTab(LEFT);
    renderViewer(otherSpelling, RIGHT);
    await screen.findByText("left, first bytes");

    disk.set(otherSpelling, "left, second bytes");
    saveOver(LEFT, LEFT, "left, second bytes");

    expect(await screen.findByText("left, second bytes")).toBeInTheDocument();
  });
});
