// Plan 177 A1, fix round 3: a comparison result is for one pair of files and
// for the number of saves at the start of its run. The cases C1 to C8 of the
// closed acceptance list are here, except C5 (a save during the run), which
// is in WorkspaceCompare.test.tsx.
//
// The route, the tabs, the close dialog, the shared save flow and
// `usePdfDocument` are real. The disk, the Rust commands and PDF.js are
// fakes; a fake page shows the bytes that its pane read.
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createMemoryHistory, createRouter, RouterProvider } from "@tanstack/react-router";
import i18n from "@/i18n";
import { routeTree } from "@/routeTree.gen";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";

const DOC_A = "A:\\docs\\a.pdf";
const DOC_B = "A:\\docs\\b.pdf";
const DOC_C = "A:\\docs\\c.pdf";
const WORK_FILE = "W:\\work\\annotations.pdf";
const VISUAL_RESULT = "Page 1: 25.0% changed";
const VISUAL_BADGE = "25.0% changed";
const TEXT_RESULT = "a word that only b has";
const NOTE = "A document was saved after this comparison started. Run the comparison again.";
/** The end that each wording of the note has, so an absent note is not only an absent wording. */
const ANY_NOTE = /Run the comparison again/;

const disk = vi.hoisted(() => new Map<string, string>());

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/tauri/windowClose", () => ({
  onWindowCloseRequested: async () => () => {},
  requestWindowClose: async () => {},
}));
vi.mock("@tauri-apps/plugin-fs", () => ({
  readFile: async (path: string) => new TextEncoder().encode(disk.get(path)),
}));
vi.mock("pdfjs-dist", () => ({
  GlobalWorkerOptions: {},
  getDocument: ({ data }: { data: Uint8Array }) => ({
    promise: Promise.resolve({
      content: new TextDecoder().decode(data),
      numPages: 1,
      getPage: async () => ({ getViewport: () => ({ width: 600, height: 850 }) }),
      destroy: () => {},
    }),
  }),
}));
vi.mock("@/components/workspace/PdfViewer", () => ({
  PdfViewer: ({ pdf }: { pdf: { content: string } }) => <div>{pdf.content}</div>,
}));

const commandFakes = vi.hoisted(() => ({
  // No signature: the default answer of the proxy, a list, is not an answer here.
  signatureState: vi.fn(async () => ({ status: "ok", data: null })),
  signedFileIsKept: vi.fn(async () => ({ status: "ok", data: false })),
  sessionSave: vi.fn(),
  compareVisualCmd: vi.fn(),
  compareTextCmd: vi.fn(),
  workFilePath: vi.fn(),
  applyAnnotationsCmd: vi.fn(),
  readFormFieldsCmd: vi.fn(),
  saveDocument: vi.fn(),
  deleteWorkFiles: vi.fn(),
}));
vi.mock("@/bindings", () => ({
  Channel: class {},
  commands: new Proxy(commandFakes, {
    get(target, property: string) {
      if (property in target) return target[property as keyof typeof target];
      return vi.fn(async () => ({ status: "ok", data: [] }));
    },
  }),
}));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";

const ok = <T,>(data: T) => ({ status: "ok", data });
const visualDiff = () =>
  ok({ pages: [{ page_index: 0, diff_image: "diff-0.png", changed_pixel_ratio: 0.25 }] });

function openTab(path: string) {
  useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false });
}

function addUnsavedNote(path: string) {
  useAnnotations.getState().add(path, {
    type: "text",
    page: 1,
    x: 1,
    y: 1,
    content: "note",
    font_size: 12,
    color: "#000000",
  } as never);
}

/** Opens Compare for A and takes the open tab of B as the right document. */
async function openCompareOfAAndB(user: UserEvent) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } });
  const router = createRouter({
    routeTree,
    history: createMemoryHistory({
      initialEntries: [`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`],
    }),
  });
  render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router as never} />
    </QueryClientProvider>,
  );
  const panel = await screen.findByRole("region", { name: "Document comparison" });
  await user.click(within(panel).getByRole("button", { name: "Choose open tab" }));
  await user.click(within(panel).getByRole("button", { name: "b.pdf" }));
  await screen.findByText("b, first bytes");
  return panel;
}

async function runComparison(user: UserEvent, panel: HTMLElement) {
  await user.click(await within(panel).findByRole("button", { name: "Run comparison" }));
}

async function closeTab(user: UserEvent, path: string) {
  await user.click(screen.getByRole("button", { name: `Close ${path.split("\\").pop()}` }));
}

/** Close the tab, "Save and continue", and choose the same file. */
async function closeTabWithSave(user: UserEvent, path: string) {
  fakeBridge.pickSavePath.mockResolvedValue(path);
  await closeTab(user, path);
  const dialog = await screen.findByRole("dialog");
  await user.click(within(dialog).getByRole("button", { name: "Save and continue" }));
  await waitForClosedTab(path);
  expect(commandFakes.saveDocument).toHaveBeenCalledExactlyOnceWith(WORK_FILE, path, null);
}

async function waitForClosedTab(path: string) {
  await waitFor(() => expect(useDocuments.getState().documents.has(path)).toBe(false));
}

describe("a comparison result and the saves of the app", () => {
  beforeAll(() => {
    window.matchMedia ??= ((query: string) => ({
      matches: false,
      media: query,
      addListener() {},
      removeListener() {},
      addEventListener() {},
      removeEventListener() {},
    })) as never;
    window.ResizeObserver ??= class {
      observe() {}
      unobserve() {}
      disconnect() {}
    } as never;
  });

  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    vi.clearAllMocks();
    resetFakeBridge();
    disk.clear();
    disk.set(DOC_A, "a, first bytes");
    disk.set(DOC_B, "b, first bytes");
    disk.set(DOC_C, "c, first bytes");
    commandFakes.sessionSave.mockResolvedValue(ok(null));
    commandFakes.compareVisualCmd.mockResolvedValue(visualDiff());
    commandFakes.compareTextCmd.mockResolvedValue(
      ok({
        pages: [{ page: 1, changes: [{ kind: "added", text: TEXT_RESULT }] }],
        left: { has_text: true, picture_pages: [] },
        right: { has_text: true, picture_pages: [] },
      }),
    );
    commandFakes.workFilePath.mockResolvedValue(ok(WORK_FILE));
    commandFakes.applyAnnotationsCmd.mockResolvedValue(ok([{ number: 9, generation: 0 }]));
    commandFakes.readFormFieldsCmd.mockResolvedValue(ok([]));
    commandFakes.saveDocument.mockImplementation(async (_source: string, target: string) => {
      disk.set(target, "saved bytes");
      return ok(null);
    });
    commandFakes.deleteWorkFiles.mockResolvedValue(ok(null));
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useWorkspace.setState({ activeTool: "edit", activePage: 0, zoomByDoc: {} });
    localStorage.setItem("onboarded", "1");
    openTab(DOC_B);
    openTab(DOC_A);
  });

  it("C1: hides the result after the first save of B from the close dialog", async () => {
    addUnsavedNote(DOC_B);
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await runComparison(user, panel);
    await within(panel).findByText(VISUAL_RESULT);

    await closeTabWithSave(user, DOC_B);

    expect(await screen.findByText("saved bytes")).toBeInTheDocument();
    expect(within(panel).queryByText(VISUAL_RESULT)).not.toBeInTheDocument();
    expect(screen.queryByText(VISUAL_BADGE)).not.toBeInTheDocument();
    expect(within(panel).getByText(NOTE)).toBeInTheDocument();
  });

  it("C2: keeps the result when the tab of B, saved before the run, closes with nothing to save", async () => {
    useDocuments.getState().setSavedPath(DOC_B, DOC_B);
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await runComparison(user, panel);
    await within(panel).findByText(VISUAL_RESULT);

    await closeTab(user, DOC_B);
    await waitForClosedTab(DOC_B);

    expect(within(panel).getByText(VISUAL_RESULT)).toBeInTheDocument();
    expect(within(panel).queryByText(ANY_NOTE)).not.toBeInTheDocument();
  });

  it("C3: shows no result of A and B after the right document changed to C during the run", async () => {
    let finish: (value: unknown) => void = () => {};
    commandFakes.compareVisualCmd.mockReturnValue(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    fakeBridge.pickPaths.mockResolvedValue([DOC_C]);
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await runComparison(user, panel);
    await user.click(within(panel).getAllByRole("button", { name: "Change" })[1]);
    await user.click(within(panel).getByRole("button", { name: "Choose file" }));
    await screen.findByText("c, first bytes");

    await act(async () => finish(visualDiff()));

    // The run has ended: its button is ready again.
    expect(await within(panel).findByRole("button", { name: "Run comparison" })).toBeEnabled();
    expect(within(panel).queryByText(VISUAL_RESULT)).not.toBeInTheDocument();
    expect(screen.queryByText(VISUAL_BADGE)).not.toBeInTheDocument();
    expect(within(panel).queryByText(ANY_NOTE)).not.toBeInTheDocument();
  });

  it("C4: hides the result after a save over the right document while its tab is open", async () => {
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await runComparison(user, panel);
    await within(panel).findByText(VISUAL_RESULT);

    act(() => useDocuments.getState().setSavedPath(DOC_B, DOC_B));

    expect(within(panel).queryByText(VISUAL_RESULT)).not.toBeInTheDocument();
    expect(within(panel).getByText(NOTE)).toBeInTheDocument();
  });

  // Plan 177 A3 P4: the timed save changes the file on the disk too.
  it("C9: hides the result after a timed save of the right document, and shows the new bytes", async () => {
    useDocuments.getState().setSavedPath(DOC_B, DOC_B);
    const stamp = { size_bytes: 1, modified_ms: 1 };
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await runComparison(user, panel);
    await within(panel).findByText(VISUAL_RESULT);

    disk.set(DOC_B, "timed bytes");
    disk.set("W:\\base.pdf", "base copy bytes");
    act(() => {
      const { startTimedSave, finishTimedSave } = useDocuments.getState();
      startTimedSave(DOC_B, { path: "W:\\base.pdf", stamp, source_stamp: stamp });
      finishTimedSave(DOC_B, {
        basePath: "W:\\base.pdf",
        written: { annotations: [], formValues: null, refs: [] },
        savedAt: 1,
        stamp,
      });
    });

    expect(within(panel).queryByText(VISUAL_RESULT)).not.toBeInTheDocument();
    expect(within(panel).getByText(NOTE)).toBeInTheDocument();
    expect(await screen.findByText("timed bytes")).toBeInTheDocument();
  });

  it("C6: keeps the result when a tab with no save at all closes", async () => {
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await runComparison(user, panel);
    await within(panel).findByText(VISUAL_RESULT);

    await closeTab(user, DOC_B);
    await waitForClosedTab(DOC_B);

    expect(within(panel).getByText(VISUAL_RESULT)).toBeInTheDocument();
    expect(within(panel).queryByText(ANY_NOTE)).not.toBeInTheDocument();
  });

  // The owner accepts this side effect: any save hides the result.
  it("C7: hides the result after a save of a third document from the close dialog", async () => {
    openTab(DOC_C);
    useDocuments.getState().setActive(DOC_A);
    addUnsavedNote(DOC_C);
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await runComparison(user, panel);
    await within(panel).findByText(VISUAL_RESULT);

    await closeTabWithSave(user, DOC_C);

    expect(within(panel).queryByText(VISUAL_RESULT)).not.toBeInTheDocument();
    expect(within(panel).getByText(NOTE)).toBeInTheDocument();
  });

  it("C8: hides a text result after the first save of B from the close dialog", async () => {
    addUnsavedNote(DOC_B);
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await user.click(within(panel).getByRole("radio", { name: "Text" }));
    await runComparison(user, panel);
    await within(panel).findByText(TEXT_RESULT);

    await closeTabWithSave(user, DOC_B);

    expect(await screen.findByText("saved bytes")).toBeInTheDocument();
    expect(within(panel).queryByText(TEXT_RESULT)).not.toBeInTheDocument();
    expect(within(panel).getByText(NOTE)).toBeInTheDocument();
  });

  // Plan 177 A6, call 21.
  it("shows no error of a pair that is not on the screen any more", async () => {
    openTab(DOC_C);
    const answers: ((answer: unknown) => void)[] = [];
    commandFakes.compareVisualCmd.mockImplementation(() => new Promise((resolve) => answers.push(resolve)));
    const damaged = { status: "error", error: { key: "pages_unreadable", data: {} } };
    const user = userEvent.setup();
    const panel = await openCompareOfAAndB(user);
    await runComparison(user, panel);

    const [, changeRight] = within(panel).getAllByRole("button", { name: "Change" });
    await user.click(changeRight);
    await user.click(within(panel).getByRole("button", { name: "Choose open tab" }));
    await user.click(within(panel).getByRole("button", { name: "c.pdf" }));
    await act(async () => answers[0](damaged));
    await within(panel).findByRole("button", { name: "Run comparison" });
    expect(within(panel).queryByRole("alert")).toBeNull();

    // The error of the pair on the screen does show.
    await runComparison(user, panel);
    await act(async () => answers[1](damaged));
    expect(await within(panel).findByRole("alert")).toBeInTheDocument();
  });
});
