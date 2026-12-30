// Plan 177 A6, controller call 33, on the screen: a tool, a Pipeline or another
// program replaces the file of the open tab. Oracle: the call and invariant I3
// (no old content shows as current). The files are a model in memory;
// `src/lib/__tests__/replacedFile.disk.test.ts` checks what they hold.
import { useEffect } from "react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createMemoryHistory, createRouter, RouterProvider } from "@tanstack/react-router";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { routeTree } from "@/routeTree.gen";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useJobsStore } from "@/stores/jobsStore";
import { useWorkspace } from "@/stores/workspaceStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
const commandFakes = vi.hoisted(() => ({}) as Record<string, unknown>);
vi.mock("@/bindings", () => ({
  Channel: class {},
  commands: new Proxy(commandFakes, {
    get: (target, name: string) =>
      target[name] ?? (async () => ({ status: "ok", data: [] })),
  }),
}));

/** The files that the viewer read, in their order. */
const reads = vi.hoisted(() => [] as string[]);
vi.mock("@/hooks/usePdfDocument", () => ({
  usePdfDocument: (
    path: string | null,
    source: string | null,
    revision: number,
    currentFile?: (path: string) => string | Promise<string>,
  ) => {
    useEffect(() => {
      if (!path || !currentFile) return;
      void Promise.resolve(currentFile(path)).then((file) => reads.push(file));
    }, [path, source, revision, currentFile]);
    if (!path) return null;
    const viewport = {
      width: 600,
      height: 850,
      scale: 1,
      convertToViewportPoint: (x: number, y: number) => [x, 850 - y],
      convertToPdfPoint: (x: number, y: number) => [x, 850 - y],
      convertToViewportRectangle: (box: number[]) => box,
    };
    const page = { getViewport: () => viewport };
    return { pdf: { numPages: 1, getPage: async () => page }, numPages: 1 };
  },
}));
vi.mock("@/components/workspace/PdfViewer", () => ({ PdfViewer: () => <canvas /> }));
vi.mock("@/components/workspace/OverlayCanvas", () => ({ OverlayCanvas: () => null }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { FakeDisk } from "@/test/saveDisk";

const NOTE: Annotation = {
  type: "note",
  page: 0,
  x: 1,
  y: 1,
  contents: "mine",
  icon: "comment",
  color: [0, 0, 0],
};
const CHANGED =
  "report.pdf has a newer version on the disk. You see the older version with your unsaved changes.";

let disk: FakeDisk;
let doc: string;

beforeAll(() => {
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as never;
  window.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  resetFakeBridge();
  localStorage.setItem("onboarded", "1");
  useAnnotations.setState({ byDoc: {} });
  useJobsStore.setState({ jobs: new Map() });
  useWorkspace.setState({ activeTool: "edit", editSubTool: "annotations", activePage: 0 });
  reads.length = 0;
  disk = new FakeDisk();
  Object.assign(commandFakes, disk.commands);
  doc = await disk.addPdf("report.pdf");
  const other = await disk.addPdf("other.pdf");
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  for (const path of [other, doc]) {
    const stamp = await disk.commands.fileStamp(path);
    const savedStamp = stamp.status === "ok" ? stamp.data : null;
    useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false, savedStamp });
  }
});

async function openTab() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } });
  const history = createMemoryHistory({ initialEntries: [`/workspace/${encodeURIComponent(doc)}`] });
  const router = createRouter({ routeTree, history });
  render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router as never} />
    </QueryClientProvider>,
  );
  await waitFor(() => expect(reads).toEqual([doc]));
}

const focusWindow = () => act(async () => void window.dispatchEvent(new Event("focus")));
const revisionOf = (path: string) => useDocuments.getState().documents.get(path)?.savedRevision;
const draw = () => act(async () => void useAnnotations.getState().add(doc, NOTE));

describe("the tab reads its file again", () => {
  it("when the window gets the focus after another program wrote the file", async () => {
    await openTab();
    await disk.changeOutside(doc);
    await focusWindow();

    await waitFor(() => expect(reads).toEqual([doc, doc]));
    expect(screen.queryByText(CHANGED)).not.toBeInTheDocument();
  });

  it("when a job of the app ends while the tab is on the screen", async () => {
    await openTab();
    useJobsStore.getState().start("job", "compress", [doc]);
    await disk.changeOutside(doc);
    act(() => useJobsStore.getState().finish("job", [doc]));

    await waitFor(() => expect(reads).toEqual([doc, doc]));
  });

  it("when the user goes back to it, also when nothing else told of the change", async () => {
    await openTab();
    await userEvent.click(await screen.findByRole("button", { name: /^other\.pdf/ }));
    await waitFor(() => expect(reads.at(-1)).toContain("other.pdf"));
    await disk.changeOutside(doc);
    const older = revisionOf(doc);
    await userEvent.click(await screen.findByRole("button", { name: /^report\.pdf/ }));

    await waitFor(() => expect(revisionOf(doc)).not.toBe(older));
    expect(reads.at(-1)).toBe(doc);
  });

  it("when a job ends under another tab, so Compare shows the new file too", async () => {
    await openTab();
    const other = disk.pathOf("other.pdf");
    const [older, { saveCount }] = [revisionOf(other), useDocuments.getState()];
    useJobsStore.getState().start("job", "merge", [other]);
    await disk.changeOutside(other);
    act(() => useJobsStore.getState().finish("job", [other]));

    await waitFor(() => expect(revisionOf(other)).not.toBe(older));
    // Compare reads its files again when this number changes.
    expect(useDocuments.getState().saveCount).not.toBe(saveCount);
  });

  it("not when nothing changed", async () => {
    await openTab();
    await focusWindow();

    expect(reads).toEqual([doc]);
  });
});

describe("with unsaved work the user decides", () => {
  beforeEach(async () => {
    await openTab();
    await draw();
    await waitFor(() => expect(disk.commands.makeBaseCopy).toHaveBeenCalledWith(doc));
    await disk.changeOutside(doc);
    await focusWindow();
    await screen.findByText(CHANGED);
  });

  it("the page and the work stay, and the work goes into a new file", async () => {
    expect(reads).toEqual([doc]);
    const copy = disk.pathOf("copy.pdf");
    fakeBridge.pickSavePath.mockResolvedValue(copy);

    await userEvent.click(screen.getByRole("button", { name: "Save as a new file" }));

    await waitFor(() => expect(screen.queryByText(CHANGED)).not.toBeInTheDocument());
    expect(await disk.contents(copy)).toEqual(["mine"]);
    expect(await disk.contents(doc)).toEqual([]);
  });

  it("the newer version opens only after a second click that names the loss", async () => {
    await userEvent.click(screen.getByRole("button", { name: "Open the newer version" }));
    const dialog = await screen.findByRole("dialog", { name: "Open the newer version?" });
    expect(dialog).toHaveTextContent("Your unsaved changes in report.pdf are lost.");
    expect(within(dialog).getByRole("button", { name: "Cancel" })).toHaveFocus();
    expect(useAnnotations.getState().byDoc[doc]).toHaveLength(1);

    await userEvent.click(within(dialog).getByRole("button", { name: "Open and lose the changes" }));

    await waitFor(() => expect(screen.queryByText(CHANGED)).not.toBeInTheDocument());
    expect(useAnnotations.getState().byDoc[doc] ?? []).toEqual([]);
    expect(reads.at(-1)).toBe(doc);
  });

  it("a save to the same name asks, and its first button makes a new file", async () => {
    const newer = disk.snapshot(doc);
    fakeBridge.pickSavePath.mockResolvedValueOnce(doc).mockResolvedValue(null);
    await userEvent.click(screen.getByRole("button", { name: "Save as a new file" }));

    const dialog = await screen.findByRole("dialog", { name: "The file has a newer version" });
    expect(within(dialog).getByRole("button", { name: "Save as a new file" })).toHaveFocus();
    expect(within(dialog).getByRole("button", { name: "Replace the newer version" })).toBeVisible();
    await userEvent.keyboard("{Escape}");

    await waitFor(() => expect(dialog).not.toBeInTheDocument());
    expect(disk.snapshot(doc)).toBe(newer);
  });
});

it("a tab whose file is gone says so, also with nothing unsaved", async () => {
  await openTab();
  await disk.remove(doc);
  await focusWindow();

  await screen.findByText(
    "report.pdf is not in its place. The disk can be missing, or somebody moved the file.",
  );
  expect(screen.queryByRole("button", { name: "Save as a new file" })).not.toBeInTheDocument();
});
