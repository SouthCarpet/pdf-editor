// Plan 177 A3 P4, step 2: the saves of one document run one after another.
// Each save reads its pending work and its source when its turn comes, so a
// second save starts from the file that the first one wrote.
//
// `FakeDisk` stands in for the Rust commands: a file is the list of texts
// in it, so each test asserts what the saved file holds. Oracle: the P4
// section of the plan ("One queue for each document covers `saveDocument`,
// `commitToolOutput`, `saveFormDraft` and the timed save").
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useAppStore } from "@/stores/appStore";
import { useDocuments } from "@/stores/documentStore";
import { useFormDrafts } from "@/stores/formDraftStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/components/ui/toast", () => ({ toast: vi.fn() }));

const commandFakes = vi.hoisted(() => ({
  applyAnnotationsCmd: vi.fn(),
  autosaveDelete: vi.fn(),
  readFormFieldsCmd: vi.fn(),
  setFormValuesCmd: vi.fn(),
  workFilePath: vi.fn(),
  saveDocument: vi.fn(),
  deleteWorkFiles: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { commitToolOutput, saveDocument, writePendingAnnotationsCopy } from "../documentSave";
import { workingSource } from "../documentFiles";
import { saveFormDraft } from "../formDraftSave";

const DOC = "A:\\docs\\contract.pdf";
const SAVED = "A:\\docs\\contract.annotated.pdf";
const OTHER = "A:\\docs\\contract.copy.pdf";
const OK = { status: "ok" as const, data: null };

/** The texts in each file. */
let disk: Record<string, string[]>;
/** Holds the next replace of a user file until the test lets it go. */
let holdReplace: Promise<void> | null;

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 0, y: 0, contents, icon: "comment", color: [0, 0, 0] };
}

function addNote(contents: string) {
  useAnnotations.getState().add(DOC, note(contents));
}

function useFakeDisk() {
  let files = 0;
  commandFakes.workFilePath.mockImplementation(async (label: string) => ({
    status: "ok",
    data: `C:\\work\\${label}-${++files}.pdf`,
  }));
  commandFakes.applyAnnotationsCmd.mockImplementation(
    async (args: { input: string; output: string; annotations: { contents: string }[] }) => {
      disk[args.output] = [...disk[args.input]!, ...args.annotations.map((a) => a.contents)];
      return { status: "ok", data: args.annotations.map((_, object) => ({ object, generation: 0 })) };
    },
  );
  commandFakes.setFormValuesCmd.mockImplementation(
    async (args: { input: string; output: string; updates: { value: string }[] }) => {
      disk[args.output] = [...disk[args.input]!, ...args.updates.map((u) => u.value)];
      return OK;
    },
  );
  commandFakes.saveDocument.mockImplementation(async (from: string, to: string) => {
    const bytes = disk[from]!;
    if (holdReplace) await holdReplace;
    disk[to] = bytes;
    return OK;
  });
  commandFakes.readFormFieldsCmd.mockResolvedValue({
    status: "ok",
    data: [{ id: "10:0", name: "Name", kind: "text", value: null, page_index: 0, rect: [0, 0, 1, 1] }],
  });
  commandFakes.deleteWorkFiles.mockResolvedValue(OK);
  commandFakes.autosaveDelete.mockResolvedValue(OK);
}

/** Starts a hold on the replace; the result lets it go. */
function holdTheReplace(): () => void {
  let release = () => {};
  holdReplace = new Promise((resolve) => {
    release = () => {
      holdReplace = null;
      resolve();
    };
  });
  return () => release();
}

describe("the save queue of a document", () => {
  beforeEach(() => {
    resetFakeBridge();
    vi.resetAllMocks();
    disk = { [DOC]: ["page"], [SAVED]: ["page"] };
    holdReplace = null;
    useFakeDisk();
    useAppStore.setState({ defaultSaveFolder: null });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useFormDrafts.setState({ byDoc: {} });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
    useDocuments.getState().setSavedPath(DOC, SAVED);
  });

  it("two_saves_of_one_document_do_not_overlap", async () => {
    const release = holdTheReplace();
    addNote("first");
    const first = saveDocument(DOC);
    await vi.waitFor(() => expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1));
    addNote("second");
    const second = saveDocument(DOC);
    release();
    await Promise.all([first, second]);

    expect(disk[SAVED]).toEqual(["page", "first", "second"]);
    expect(useAnnotations.getState().byDoc[DOC]).toEqual([]);
  });

  it("a second Save with nothing left to write does not write", async () => {
    const release = holdTheReplace();
    addNote("first");
    const first = saveDocument(DOC);
    const second = saveDocument(DOC);
    await vi.waitFor(() => expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1));
    release();

    expect((await second).outcome).toBe("saved");
    await first;
    expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1);
  });

  // The user picked a new file name while the first save still wrote. The
  // first save takes the note, so nothing is pending when the Save as runs;
  // the picked file must still come to exist, with all the work in it.
  it("a Save as behind a save writes the picked file", async () => {
    const release = holdTheReplace();
    addNote("first");
    const first = saveDocument(DOC);
    fakeBridge.pickSavePath.mockResolvedValue(OTHER);
    const saveAs = saveDocument(DOC, { forcePrompt: true });
    await vi.waitFor(() => expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1));
    release();
    await Promise.all([first, saveAs]);

    expect(disk[OTHER]).toEqual(["page", "first"]);
    expect(useDocuments.getState().documents.get(DOC)?.savedPath).toBe(OTHER);
  });

  it("a Save behind a Save as goes to the new file, not to the old one", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(OTHER);
    const release = holdTheReplace();
    addNote("first");
    const saveAs = saveDocument(DOC, { forcePrompt: true });
    await vi.waitFor(() => expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1));
    addNote("second");
    const save = saveDocument(DOC);
    release();
    await Promise.all([saveAs, save]);

    expect(disk[OTHER]).toEqual(["page", "first", "second"]);
    expect(disk[SAVED]).toEqual(["page"]);
  });

  it("a tool save behind a save starts from the file that the save wrote", async () => {
    const release = holdTheReplace();
    addNote("first");
    const save = saveDocument(DOC);
    fakeBridge.pickSavePath.mockResolvedValue(SAVED);
    const tool = commitToolOutput(DOC, DOC, ".edited", async (output) => {
      disk[output] = [...disk[workingSource(DOC)]!, "edited text"];
      return { status: "ok" };
    });
    await vi.waitFor(() => expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1));
    release();
    await Promise.all([save, tool]);

    expect(disk[SAVED]).toEqual(["page", "first", "edited text"]);
  });

  it("a form save behind a save starts from the file that the save wrote", async () => {
    const release = holdTheReplace();
    addNote("first");
    const save = saveDocument(DOC);
    await vi.waitFor(() => expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1));
    useFormDrafts.getState().setValue(DOC, "10:0", "Bob");
    const form = saveFormDraft(DOC, SAVED);
    release();
    await Promise.all([save, form]);

    expect(disk[SAVED]).toEqual(["page", "first", "Bob"]);
  });

  it("a print copy behind a save holds the item once", async () => {
    const release = holdTheReplace();
    addNote("first");
    const save = saveDocument(DOC);
    await vi.waitFor(() => expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1));
    const print = writePendingAnnotationsCopy(DOC, "C:\\work\\print.pdf");
    release();
    await Promise.all([save, print]);

    expect(disk["C:\\work\\print.pdf"]).toEqual(["page", "first"]);
  });

  it("a save that throws does not stop the next one", async () => {
    commandFakes.saveDocument.mockRejectedValueOnce(new Error("ipc closed"));
    addNote("first");
    const first = saveDocument(DOC);
    const second = saveDocument(DOC);

    await expect(first).rejects.toThrow("ipc closed");
    expect((await second).outcome).toBe("saved");
    expect(disk[SAVED]).toEqual(["page", "first"]);
  });

  it("a save of another document does not wait", async () => {
    const release = holdTheReplace();
    addNote("first");
    const slow = saveDocument(DOC);
    await vi.waitFor(() => expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1));
    holdReplace = null;
    disk[OTHER] = ["other page"];
    useDocuments.getState().add({ id: OTHER, path: OTHER, pageCount: 1, dirty: false });
    useDocuments.getState().setSavedPath(OTHER, OTHER);
    useAnnotations.getState().add(OTHER, note("other note"));

    expect((await saveDocument(OTHER)).outcome).toBe("saved");
    expect(disk[OTHER]).toEqual(["other page", "other note"]);
    release();
    await slow;
  });
});
