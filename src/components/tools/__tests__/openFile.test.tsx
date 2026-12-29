// Plan 177 A6, controller call 16: a file tool starts with the file of the
// open document. Oracle: the call and the brief of part H2: the row says when
// the file has no unsaved edits, and no path of a base copy is ever shown.
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ReactElement } from "react";
import i18n from "@/i18n";
import { OpenFilesProvider } from "@/components/opening/OpenFilesProvider";
import { useDocuments } from "@/stores/documentStore";
import { useJobsStore } from "@/stores/jobsStore";
import { emitFileDrop, fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { CompressTool } from "../CompressTool";
import { ConvertTool } from "../ConvertTool";
import { ExtractTool } from "../ExtractTool";
import { MergeTool } from "../MergeTool";
import { OptimizeTool } from "../OptimizeTool";
import { SplitTool } from "../SplitTool";
import { UnlockTool } from "../UnlockTool";

const mocks = vi.hoisted(() => ({
  search: {} as Record<string, unknown>,
  save: vi.fn(),
  toastFailure: vi.fn(),
  detect: vi.fn(),
  pageCount: vi.fn(),
  compress: vi.fn(),
}));

vi.mock("@tanstack/react-router", () => ({
  useNavigate: () => vi.fn(),
  useSearch: () => mocks.search,
}));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/lib/pickTarget", () => ({ pickTarget: async () => "C:\\out\\small.pdf" }));
vi.mock("@/lib/documentSave", () => ({
  saveDocument: mocks.save,
  toastSaveFailure: mocks.toastFailure,
}));
vi.mock("@/bindings", () => ({
  commands: {
    detectPdfEncryption: mocks.detect,
    listOcrBackends: async () => [],
    pageCountCmd: mocks.pageCount,
    compressPdfCmd: mocks.compress,
  },
}));

const TOOLS: [string, () => ReactElement][] = [
  ["Merge", () => <MergeTool />],
  ["Split", () => <SplitTool />],
  ["Extract", () => <ExtractTool />],
  ["Compress", () => <CompressTool />],
  ["Optimise", () => <OptimizeTool />],
  ["Unlock", () => <UnlockTool />],
  ["Convert", () => <ConvertTool />],
];
const DOC = "C:\\in\\zmluva.pdf";
const NOTE = "Without your unsaved changes";

const documents = () => useDocuments.getState();
const files = () => screen.queryAllByRole("button", { name: /^Remove from list/ });
const row = () => files()[0].closest("li") as HTMLElement;

function openTab(path = DOC) {
  documents().add({ id: path, path, pageCount: 3, dirty: false });
}
async function show(tool: ReactElement) {
  render(<OpenFilesProvider>{tool}</OpenFilesProvider>);
  await waitFor(() => expect(fakeBridge.onFileDrop).toHaveBeenCalled());
}
const drop = (...paths: string[]) => act(async () => emitFileDrop({ kind: "drop", paths }));

beforeEach(async () => {
  resetFakeBridge();
  mocks.search = {};
  mocks.save.mockReset().mockResolvedValue({ outcome: "saved" });
  mocks.toastFailure.mockReset();
  mocks.detect.mockReset().mockResolvedValue({ status: "ok", data: false });
  mocks.pageCount.mockReset().mockResolvedValue({ status: "ok", data: 3 });
  mocks.compress.mockReset().mockResolvedValue({ status: "ok", data: { output_paths: [] } });
  useJobsStore.setState({ jobs: new Map() });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  await i18n.changeLanguage("en-GB");
});

describe.each(TOOLS)("%s", (_name, tool) => {
  it("the_open_file_is_in_the_list", async () => {
    openTab("C:\\in\\other.pdf");
    openTab();
    await show(tool());
    expect(files()).toHaveLength(1);
    expect(screen.getByTitle(DOC)).toBeInTheDocument();
    expect(screen.queryByText(NOTE)).toBeNull();

    await userEvent.click(files()[0]);
    expect(files()).toHaveLength(0);
    expect(documents().documents.size).toBe(2);
  });

  it("starts with no file when no document is open", async () => {
    await show(tool());
    expect(files()).toHaveLength(0);
  });
});

describe("the file of the open document", () => {
  it("is the saved file of the user, not the base copy of the app", async () => {
    openTab();
    documents().setSavedPath(DOC, "C:\\in\\zmluva.annotated.pdf");
    documents().startTimedSave(DOC, {
      path: "C:\\AppData\\base\\77.pdf",
      stamp: { modified_ms: 1, size_bytes: 1 },
      source_stamp: { modified_ms: 1, size_bytes: 1 },
    });
    await show(<CompressTool />);
    expect(screen.getByTitle("C:\\in\\zmluva.annotated.pdf")).toBeInTheDocument();
    expect(document.body.innerHTML).not.toContain("77.pdf");
  });

  it("with unsaved edits says that it goes in without them, and does so", async () => {
    openTab();
    documents().markDirty(DOC, true);
    await show(<CompressTool />);
    expect(within(row()).getByText(NOTE)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Compress" }));
    expect(mocks.compress).toHaveBeenCalledWith(expect.objectContaining({ input: DOC }));
    expect(mocks.save).not.toHaveBeenCalled();
  });

  it("goes in with the edits after Save first, also when it has a new name", async () => {
    openTab();
    documents().markDirty(DOC, true);
    const saved = "C:\\in\\zmluva.annotated.pdf";
    mocks.save.mockImplementation(async () => {
      documents().markDirty(DOC, false);
      documents().setSavedPath(DOC, saved);
      return { outcome: "saved" };
    });
    await show(<CompressTool />);
    await userEvent.click(within(row()).getByRole("button", { name: "Save first: zmluva.pdf" }));
    expect(mocks.save).toHaveBeenCalledExactlyOnceWith(DOC);
    expect(screen.queryByText(NOTE)).toBeNull();
    expect(screen.getByTitle(saved)).toBeInTheDocument();
    expect(files()[0]).toHaveFocus();

    await userEvent.click(screen.getByRole("button", { name: "Compress" }));
    expect(mocks.compress).toHaveBeenCalledWith(expect.objectContaining({ input: saved }));
  });

  it("stays without the edits when the save fails or is cancelled", async () => {
    openTab();
    documents().markDirty(DOC, true);
    const failed = { outcome: "failed", error: { key: "file_locked", data: null } };
    mocks.save.mockResolvedValueOnce(failed).mockResolvedValueOnce({ outcome: "cancelled" });
    await show(<CompressTool />);
    const save = within(row()).getByRole("button", { name: "Save first: zmluva.pdf" });
    await userEvent.click(save);
    expect(mocks.toastFailure).toHaveBeenCalledWith(failed, DOC);
    await userEvent.click(save);
    expect(within(row()).getByText(NOTE)).toBeInTheDocument();
    expect(save).toHaveFocus();
  });

  it("says what to do with a text edit that no save can write", async () => {
    openTab();
    documents().markDirty(DOC, true);
    mocks.save.mockResolvedValue({ outcome: "nothing-to-save" });
    await show(<CompressTool />);
    await userEvent.click(within(row()).getByRole("button", { name: "Save first: zmluva.pdf" }));
    expect(within(row()).getByText("Apply the text edit or the page changes first, then save.")).toBeInTheDocument();
  });

  it("says the same about a file that came by a drop and is open in a tab", async () => {
    openTab("C:\\in\\b.pdf");
    openTab();
    documents().markDirty("C:\\in\\b.pdf", true);
    await show(<MergeTool />);
    await drop("c:\\in\\B.pdf", "C:\\in\\closed.pdf");
    const notes = files().map((button) => button.closest("li")?.textContent?.includes(NOTE));
    expect(notes).toEqual([false, true, false]);
  });

  it("stays in the list after its tab closes", async () => {
    openTab();
    await show(<MergeTool />);
    act(() => documents().close(DOC));
    expect(screen.getByTitle(DOC)).toBeInTheDocument();
  });

  it("is read again after a save to the same path", async () => {
    openTab();
    await show(<SplitTool />);
    const before = mocks.pageCount.mock.calls.length;
    act(() => documents().setSavedPath(DOC, DOC));
    await waitFor(() => expect(mocks.pageCount.mock.calls.length).toBe(before + 1));
  });

  it("is checked for a password at once by Unlock", async () => {
    openTab();
    await show(<UnlockTool />);
    expect(mocks.detect).toHaveBeenCalledExactlyOnceWith(DOC);
    expect(screen.getByText(i18n.t("tools:unlock.not_encrypted"))).toBeInTheDocument();
  });

  it("gives way to the file that Convert of a document names", async () => {
    openTab();
    mocks.search = { direction: "export", file: "C:\\in\\named.pdf" };
    await show(<ConvertTool />);
    expect(screen.getByTitle("C:\\in\\named.pdf")).toBeInTheDocument();
  });

  it("does not go into Convert to PDF, which takes no PDF", async () => {
    openTab();
    mocks.search = { direction: "import" };
    await show(<ConvertTool />);
    expect(files()).toHaveLength(0);
  });
});
