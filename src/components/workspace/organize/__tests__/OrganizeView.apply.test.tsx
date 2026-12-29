// Plan 177 A1, task 2 (spec 6.8, Safe save): Organize writes its stage files
// into the app work folder, never next to the file the user chose, and
// deletes every work file of the run when the run ends, also after a failed
// stage.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type * as pdfjs from "pdfjs-dist";
import { commands } from "@/bindings";
import i18n from "@/i18n";
import { historyStore } from "@/stores/historyStore";
import { useDocuments } from "@/stores/documentStore";
import { useOrganizeStore } from "@/stores/organizeStore";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { hasUnsavedWork } from "@/lib/unsavedWork";
import { hasPanelDraft } from "@/hooks/usePanelDraft";
import { changes, card, DOC, LARGE, selectedNames, showOrganize, stubGridSize } from "./organizeScreen";

vi.mock("../../PdfViewer", () => ({ PdfViewer: () => <div /> }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({
  commands: {
    pageCountCmd: vi.fn(),
    reorderPagesCmd: vi.fn(),
    rotatePagesCmd: vi.fn(),
    extractPagesCmd: vi.fn(),
    mergePdfsCmd: vi.fn(),
    insertBlankPageCmd: vi.fn(),
    saveDocument: vi.fn(),
    workFilePath: vi.fn(),
    deleteWorkFiles: vi.fn(),
  },
}));

const CHOSEN = "A:\\docs\\order.organized.pdf";
const WORK = "C:\\Users\\me\\AppData\\Roaming\\PdfEditor\\PdfEditor\\data\\work";
const pdf = { numPages: 4 } as unknown as pdfjs.PDFDocumentProxy;
const OK = { status: "ok" as const, data: { output_paths: [] } };

/** Every work path the fake `workFilePath` handed out, in order. */
let handedOut: string[] = [];

/** Every `output` that a tool command of the run was asked to write. */
function toolOutputs(): string[] {
  const tools = [
    commands.reorderPagesCmd,
    commands.insertBlankPageCmd,
    commands.rotatePagesCmd,
    commands.extractPagesCmd,
    commands.mergePdfsCmd,
  ];
  return tools.flatMap((tool) =>
    vi.mocked(tool).mock.calls.map(([args]) => (args as { output: string }).output),
  );
}

function deletedWorkFiles(): string[] {
  return vi.mocked(commands.deleteWorkFiles).mock.calls.flatMap(([paths]) => paths);
}

function folderOf(path: string): string {
  return path.slice(0, path.lastIndexOf("\\"));
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("Organize work folder", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    historyStore.setState({ byDoc: {} });
    useOrganizeStore.setState({ byDoc: {} });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    resetFakeBridge();
    vi.clearAllMocks();
    stubGridSize(LARGE);
    handedOut = [];
    fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
    vi.mocked(commands.workFilePath).mockImplementation(async (label: string) => {
      const path = `${WORK}\\${label}-${handedOut.length + 1}.pdf`;
      handedOut.push(path);
      return { status: "ok", data: path };
    });
    vi.mocked(commands.deleteWorkFiles).mockResolvedValue({ status: "ok", data: null });
    vi.mocked(commands.reorderPagesCmd).mockResolvedValue(OK);
    vi.mocked(commands.insertBlankPageCmd).mockResolvedValue(OK);
    vi.mocked(commands.rotatePagesCmd).mockResolvedValue(OK);
    vi.mocked(commands.saveDocument).mockResolvedValue({ status: "ok", data: null });
  });

  // Plan 177 A3 P4: the timed save waits for page changes that are not
  // applied yet.
  it("holds a draft from a page change until Undo", async () => {
    const user = userEvent.setup();
    showOrganize(pdf);
    expect(hasPanelDraft(DOC)).toBe(false);
    fireEvent.click(card("Page 1"));
    await user.click(screen.getByRole("button", { name: "Insert blank page" }));
    expect(hasPanelDraft(DOC)).toBe(true);
    act(() => historyStore.getState().undo(DOC));
    expect(hasPanelDraft(DOC)).toBe(false);
  });

  // Spec 6.8: "Today the code leaves helper files in the user's folder."
  // Input: one blank page after page 1 (stages reorder and insert_blank),
  // saved as A:\docs\order.organized.pdf. Expected: only that final file
  // lies in A:\docs.
  it("organize_leaves_no_file_in_user_folder", async () => {
    const user = userEvent.setup();
    showOrganize(pdf);
    fireEvent.click(card("Page 1"));
    await user.click(screen.getByRole("button", { name: "Insert blank page" }));
    await user.click(screen.getByRole("button", { name: "Apply changes" }));

    await waitFor(() =>
      expect(commands.saveDocument).toHaveBeenCalledWith(expect.any(String), CHOSEN, null),
    );
    const inUserFolder = toolOutputs().filter((output) => folderOf(output) === "A:\\docs");
    expect(inUserFolder).toEqual([]);
    expect(vi.mocked(commands.saveDocument).mock.calls.at(-1)?.[1]).toBe(CHOSEN);
  });

  // Spec 6.8: after a save the tab shows the saved file, so the next
  // Organize run starts from it and keeps the earlier result.
  it("organize_starts_from_the_saved_file", async () => {
    useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 4, dirty: false });
    useDocuments.getState().setSavedPath(DOC, CHOSEN);
    const user = userEvent.setup();
    showOrganize(pdf);
    fireEvent.click(card("Page 1"));
    await user.click(screen.getByRole("button", { name: "Insert blank page" }));
    await user.click(screen.getByRole("button", { name: "Apply changes" }));

    await waitFor(() => expect(commands.reorderPagesCmd).toHaveBeenCalled());
    expect(vi.mocked(commands.reorderPagesCmd).mock.calls[0]?.[0]).toMatchObject({ input: CHOSEN });
  });

  // Review focus 3: four stages (reorder, blank, blank, rotate); the first
  // blank (stage 2) fails. Expected: no save to the user's path, and every
  // work path the run asked for is deleted.
  it("organize_failure_deletes_stage_files", async () => {
    vi.mocked(commands.insertBlankPageCmd).mockResolvedValueOnce({
      status: "error",
      error: { key: "io_error", data: { detail: "disk_full" } },
    });
    const user = userEvent.setup();
    showOrganize(pdf);
    fireEvent.click(card("Page 1"));
    await user.click(screen.getByRole("button", { name: "Insert blank page" }));
    await user.click(card("Page 3, was 2"));
    await user.click(screen.getByRole("button", { name: "Insert blank page" }));
    await user.click(card("Page 1"));
    await user.click(screen.getByRole("button", { name: "Rotate right" }));
    await user.click(screen.getByRole("button", { name: "Apply changes" }));

    // The message shows after the run has deleted its work files.
    expect(
      await screen.findByText("The disk is full. Make space on the disk, or save to a different disk."),
    ).toBeInTheDocument();
    expect(commands.insertBlankPageCmd).toHaveBeenCalledTimes(1);
    expect(commands.rotatePagesCmd).not.toHaveBeenCalled();
    expect(commands.saveDocument).not.toHaveBeenCalledWith(expect.anything(), CHOSEN, null);
    expect(toolOutputs().every((output) => handedOut.includes(output))).toBe(true);
    expect([...deletedWorkFiles()].sort()).toEqual([...handedOut].sort());
  });

  it("writes a document whose own pages are all deleted and one blank page stays", async () => {
    const user = userEvent.setup();
    showOrganize(pdf);
    fireEvent.click(card("Page 1"));
    fireEvent.click(card("Page 4"), { shiftKey: true });
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await user.click(screen.getByRole("button", { name: "Insert blank page" }));
    await user.click(screen.getByRole("button", { name: "Apply changes" }));

    await waitFor(() => expect(commands.insertBlankPageCmd).toHaveBeenCalled());
    expect(vi.mocked(commands.reorderPagesCmd).mock.calls[0]?.[0]).toMatchObject({ new_order: [] });
    expect(vi.mocked(commands.insertBlankPageCmd).mock.calls[0]?.[0]).toMatchObject({
      after_page_index: -1,
    });
  });

  // The plan stays for a second try, and the page of the work is the active
  // one at its new place when the saved file is there.
  it("keeps the plan after a failed save and shows the page of the work after a good one", async () => {
    vi.mocked(commands.saveDocument).mockResolvedValueOnce({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    const user = userEvent.setup();
    const { load } = showOrganize(pdf);
    fireEvent.click(card("Page 1"));
    await user.click(screen.getByRole("button", { name: "Reverse order" }));
    await user.click(screen.getByRole("button", { name: "Apply changes" }));
    expect(await screen.findByRole("alert")).toBeVisible();
    expect(changes()).toBe("3 changes wait");
    expect(hasUnsavedWork(DOC)).toBe(true);

    await user.click(screen.getByRole("button", { name: "Apply changes" }));
    await waitFor(() => expect(changes()).toBe("No changes"));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(hasUnsavedWork(DOC)).toBe(false);
    expect(screen.getByRole("listbox")).toHaveFocus();
    // The old file is on the screen, with the pages as the user applied them.
    expect(card("Page 4, was 1")).toBeVisible();
    load({ numPages: 4 } as unknown as pdfjs.PDFDocumentProxy);
    expect(screen.getByTestId("active-page")).toHaveTextContent("4");
    expect(card("Page 4")).toBeVisible();
  });
});

describe("Insert from PDF", () => {
  beforeEach(() => {
    useOrganizeStore.setState({ byDoc: {} });
    resetFakeBridge();
    stubGridSize(LARGE);
    fakeBridge.pickPaths.mockResolvedValue(["A:\\docs\\other.pdf"]);
  });

  const insert = async (count: number, ranges?: string) => {
    vi.mocked(commands.pageCountCmd).mockResolvedValue({ status: "ok", data: count });
    const user = userEvent.setup();
    showOrganize(pdf);
    await user.click(screen.getByRole("button", { name: "Insert from PDF" }));
    const field = await screen.findByRole("textbox", { name: /^Pages from other\.pdf/ });
    expect(field).toHaveFocus();
    if (ranges) await user.clear(field);
    await user.type(field, `${ranges ?? ""}{Enter}`);
  };

  it.each([
    [1, "1 change waits"],
    [300, "300 changes wait"],
  ])("puts all of %i pages to the end", async (count, expected) => {
    await insert(count);
    expect(changes()).toBe(expected);
    expect(card("Page 5, Page 1 of other.pdf")).toBeVisible();
    expect(screen.getByRole("listbox")).toHaveFocus();
  });

  it("takes the pages that the user names and puts them after the selection", async () => {
    vi.mocked(commands.pageCountCmd).mockResolvedValue({ status: "ok", data: 9 });
    await insert(9, "2, 5-6");
    expect(card("Page 6, Page 5 of other.pdf")).toBeVisible();
    expect(changes()).toBe("3 changes wait");
  });

  it("says that a file needs its password and stages nothing", async () => {
    vi.mocked(commands.pageCountCmd).mockResolvedValue({
      status: "error",
      error: { key: "password_required", data: null },
    });
    const user = userEvent.setup();
    showOrganize(pdf);
    await user.click(screen.getByRole("button", { name: "Insert from PDF" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/^other\.pdf cannot be used\. .*password/i);
    expect(changes()).toBe("No changes");
    expect(selectedNames()).toEqual([]);
  });
});
