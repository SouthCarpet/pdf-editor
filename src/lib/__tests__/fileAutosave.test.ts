// Plan 177 A3 P4: when the timer saves a document into its file, when it
// must not, and what the user is told. Oracle: the P4 section of the plan,
// owner decision Q-1 (only after the first manual save in this session), and
// the section "States and damaged input" of the brief of P4.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderHook } from "@testing-library/react";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useAppStore } from "@/stores/appStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { useDocuments } from "@/stores/documentStore";
import { historyStore } from "@/stores/historyStore";
import { useSignedTarget } from "@/stores/signedTargetStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
const toast = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/toast", () => ({ toast, ToastAction: "button" }));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { FakeDisk, failure, ok } from "@/test/saveDisk";
import { usePanelDraft } from "@/hooks/usePanelDraft";
import { saveDocument } from "../documentSave";
import { fileAutosaveMinutes, startBaseCopyCleanup, startFileAutosave } from "../fileAutosave";
import { putRecoveryRecord } from "../recoveryRecord";
import { hasUnsavedWork, unsavedDocIds } from "../unsavedWork";

const MINUTE = 60_000;
const SAVED = "A:\\docs\\saved.pdf";

let disk: FakeDisk;
let doc: string;
let stops: (() => void)[];

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 0, y: 0, contents, icon: "comment", color: [0, 0, 0] };
}

const draw = (contents: string, path = doc) => useAnnotations.getState().add(path, note(contents));
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const documentOf = (path: string) => useDocuments.getState().documents.get(path);
/** The messages that the user saw: title and cause. */
const messages = () => toast.mock.calls.map(([{ title, description }]) => [title, description]);

async function openPdf(name: string): Promise<string> {
  const path = await disk.addPdf(name);
  useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false });
  return path;
}

async function manualSave(path = doc, target = SAVED): Promise<void> {
  fakeBridge.pickSavePath.mockResolvedValue(target);
  expect(await saveDocument(path)).toEqual({ outcome: "saved" });
}

/** The document is saved once by the user and has a new drawing. */
async function savedWithNewWork(): Promise<void> {
  draw("before");
  await manualSave();
  draw("new");
}

/** Holds the next replace of a user file until the result is called. */
function holdTheReplace(): () => void {
  const replace = disk.commands.saveDocument.getMockImplementation()!;
  let release = () => {};
  const held = new Promise<void>((done) => (release = done));
  disk.commands.saveDocument.mockImplementationOnce(async (...args) => {
    await held;
    return replace(...args);
  });
  return release;
}

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  vi.useFakeTimers({ now: Date.UTC(2026, 11, 23, 9) });
  resetFakeBridge();
  toast.mockClear();
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useAnnotations.setState({ byDoc: {} });
  historyStore.setState({ byDoc: {} });
  useCloseGuard.setState({ pending: null });
  useAppStore.setState({ autosaveToFileIntervalMin: 5 });
  disk = new FakeDisk();
  Object.assign(commandFakes, disk.commands);
  doc = await openPdf("contract.pdf");
  stops = [startFileAutosave(), startBaseCopyCleanup()];
});

afterEach(() => {
  for (const stop of stops) stop();
  vi.useRealTimers();
});

describe("when the timer saves", () => {
  it("autosave_to_file_waits_for_first_manual_save", async () => {
    draw("first");
    await pass(60 * MINUTE);
    expect(await disk.contents(doc)).toEqual([]);
    expect(disk.commands.saveDocument).not.toHaveBeenCalled();
    expect(fakeBridge.pickSavePath).not.toHaveBeenCalled();

    await manualSave();
    draw("second");
    await pass(6 * MINUTE);
    expect(await disk.contents(SAVED)).toEqual(["first", "second"]);
    expect(hasUnsavedWork(doc)).toBe(false);
  });

  it("saves one interval after the first change, and says nothing", async () => {
    await savedWithNewWork();
    await pass(4 * MINUTE + 50_000);
    expect(await disk.contents(SAVED)).toEqual(["before"]);
    await pass(20_000);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
    expect(toast).not.toHaveBeenCalled();
  });

  it("saves the documents that are not on screen too", async () => {
    await savedWithNewWork();
    const other = await openPdf("other.pdf");
    expect(useDocuments.getState().activeDocId).toBe(other);
    await pass(6 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });

  it("does not write again when nothing changed since the last timed save", async () => {
    await savedWithNewWork();
    await pass(6 * MINUTE);
    const stamp = await disk.commands.fileStamp(SAVED);
    await pass(60 * MINUTE);

    expect(await disk.commands.fileStamp(SAVED)).toEqual(stamp);
  });

  it("runs one save after a sleep of five hours", async () => {
    await savedWithNewWork();
    disk.commands.saveDocument.mockClear();
    await pass(10_000);
    vi.setSystemTime(Date.now() + 300 * MINUTE);
    await pass(30_000);

    expect(disk.commands.saveDocument).toHaveBeenCalledTimes(1);
    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });

  it("starts the interval again when the clock goes back", async () => {
    await savedWithNewWork();
    await pass(10_000);
    vi.setSystemTime(Date.now() - 300 * MINUTE);
    await pass(4 * MINUTE);
    expect(await disk.contents(SAVED)).toEqual(["before"]);
    await pass(2 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });

  it("writes nothing when the setting is Off", async () => {
    useAppStore.setState({ autosaveToFileIntervalMin: 0 });
    await savedWithNewWork();
    await pass(300 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before"]);
    expect(hasUnsavedWork(doc)).toBe(true);
  });

  it("uses the interval of the setting", async () => {
    useAppStore.setState({ autosaveToFileIntervalMin: 30 });
    await savedWithNewWork();
    await pass(29 * MINUTE);
    expect(await disk.contents(SAVED)).toEqual(["before"]);
    await pass(2 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });

  it.each([undefined, null, "5", 7, -1, Number.NaN, {}])(
    "takes five minutes for the damaged setting %s",
    (stored) => {
      expect(fileAutosaveMinutes(stored)).toBe(5);
    },
  );
});

describe("when the timer waits", () => {
  it("autosave_waits_for_open_text_draft", async () => {
    await savedWithNewWork();
    useDocuments.getState().markDirty(doc, true);
    await pass(60 * MINUTE);
    expect(await disk.contents(SAVED)).toEqual(["before"]);
    useDocuments.getState().markDirty(doc, false);
    await pass(5_000);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });

  it("waits while a tool panel holds a draft of this document", async () => {
    await savedWithNewWork();
    const panel = renderHook(() => usePanelDraft(doc, true));
    await pass(60 * MINUTE);
    expect(await disk.contents(SAVED)).toEqual(["before"]);
    panel.unmount();
    await pass(5_000);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });

  it("does not wait for a panel draft of another document", async () => {
    await savedWithNewWork();
    renderHook(() => usePanelDraft("A:\\docs\\other.pdf", true));
    await pass(6 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });

  it("waits while the close question is open", async () => {
    await savedWithNewWork();
    void useCloseGuard.getState().request("tab", [doc]);
    await pass(60 * MINUTE);
    expect(await disk.contents(SAVED)).toEqual(["before"]);
    useCloseGuard.getState().dismiss();
    await pass(5_000);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });
});

describe("the unsaved mark (M10)", () => {
  it("nothing is asked after a timed save, and an undo or a new item is unsaved again", async () => {
    await savedWithNewWork();
    expect(unsavedDocIds()).toEqual([doc]);
    await pass(6 * MINUTE);
    expect(unsavedDocIds()).toEqual([]);

    historyStore.getState().undo(doc);
    expect(unsavedDocIds()).toEqual([doc]);
    historyStore.getState().redo(doc);
    expect(unsavedDocIds()).toEqual([]);
    draw("one more");
    expect(unsavedDocIds()).toEqual([doc]);
  });
});

describe("a file with a right signature", () => {
  it("autosave_to_file_never_writes_signed_file", async () => {
    await savedWithNewWork();
    // As after the Undo of a tool: the saved file holds the signed content.
    disk.files.get(SAVED)!.signature = "right";
    await pass(60 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before"]);
    expect(hasUnsavedWork(doc)).toBe(true);
    expect(disk.baseCopies()).toEqual([]);
    expect(messages()).toEqual([
      [
        "saved.pdf was not saved automatically.",
        "The file has a digital signature, and an automatic save would break it. " +
          "To keep your changes, save the document under another name.",
      ],
    ]);
  });

  it("is not written when the check cannot read it", async () => {
    await savedWithNewWork();
    disk.commands.signedFileIsKept.mockResolvedValue(failure("pdf_corrupted", "bad xref"));
    await pass(60 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before"]);
    expect(disk.baseCopies()).toEqual([]);
    expect(messages()).toHaveLength(1);
  });
});

describe("a timed save that fails", () => {
  const LOCKED = failure("io_error", "file_locked");

  it("tells it once, tries again, and tells it again only after it worked", async () => {
    await savedWithNewWork();
    disk.commands.saveDocument.mockResolvedValueOnce(LOCKED).mockResolvedValueOnce(LOCKED);
    await pass(11 * MINUTE);
    expect(disk.commands.saveDocument).toHaveBeenCalledTimes(3);
    expect(messages()).toEqual([
      [
        "saved.pdf was not saved automatically.",
        "The file is open in another program. Close it there, then try again.",
      ],
    ]);
    expect(hasUnsavedWork(doc)).toBe(true);

    await pass(6 * MINUTE);
    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
    draw("later");
    disk.commands.saveDocument.mockResolvedValueOnce(LOCKED);
    await pass(6 * MINUTE);
    expect(messages()).toHaveLength(2);
  });

  it("a read-only file stays as it is, and the work stays unsaved", async () => {
    await savedWithNewWork();
    disk.commands.saveDocument.mockResolvedValue(failure("io_error", "access_denied"));
    await pass(6 * MINUTE);

    expect(messages()[0][1]).toContain("Windows refused access to this file or folder.");
    expect(await disk.contents(SAVED)).toEqual(["before"]);
    expect(hasUnsavedWork(doc)).toBe(true);
  });

  it("a full disk at the base copy stops the save before it starts", async () => {
    await savedWithNewWork();
    disk.commands.makeBaseCopy.mockResolvedValue(failure("io_error", "disk_full"));
    await pass(6 * MINUTE);

    expect(messages()[0][1]).toContain("The disk is full.");
    expect(await disk.contents(SAVED)).toEqual(["before"]);
    expect(documentOf(doc)?.timedSave).toBeUndefined();
  });

  it("a file that is gone, or on a drive that is not there, is not made again", async () => {
    await savedWithNewWork();
    await disk.remove(SAVED);
    await pass(60 * MINUTE);

    expect(disk.exists(SAVED)).toBe(false);
    expect(messages()).toHaveLength(1);
    expect(messages()[0][1]).toContain("it is no longer there");
    expect(hasUnsavedWork(doc)).toBe(true);
  });

  it("a lost base copy stops the save and offers Save As", async () => {
    await savedWithNewWork();
    await pass(6 * MINUTE);
    await disk.remove(documentOf(doc)!.timedSave!.basePath);
    draw("later");
    await pass(6 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
    expect(messages()[0][1]).toContain("The app's copy of this document is damaged or missing");
    const { props } = toast.mock.calls[0][0].action;
    fakeBridge.pickSavePath.mockResolvedValue("A:\\docs\\other.pdf");
    props.onClick();
    await pass(1_000);
    expect(await disk.contents("A:\\docs\\other.pdf")).toEqual(["before", "new", "later"]);
    expect(hasUnsavedWork(doc)).toBe(false);
  });
});

describe("a file that another program changed (M12)", () => {
  it("the own saves of the app are no outside change", async () => {
    await savedWithNewWork();
    await pass(6 * MINUTE);
    draw("second");
    await pass(6 * MINUTE);
    draw("third");
    fakeBridge.pickSavePath.mockClear();
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });

    expect(await disk.contents(SAVED)).toEqual(["before", "new", "second", "third"]);
    expect(fakeBridge.pickSavePath).not.toHaveBeenCalled();
    expect(toast).not.toHaveBeenCalled();
  });

  it("stops the timed save with one message, and Save then asks for a new name", async () => {
    await savedWithNewWork();
    await disk.changeOutside(SAVED);
    const stamp = await disk.commands.fileStamp(SAVED);
    await pass(60 * MINUTE);
    expect(await disk.commands.fileStamp(SAVED)).toEqual(stamp);
    expect(messages()).toHaveLength(1);
    expect(messages()[0][1]).toContain("The file was changed by another program");

    const ask = vi.spyOn(useSignedTarget.getState(), "ask").mockResolvedValueOnce("other-name");
    fakeBridge.pickSavePath.mockResolvedValue("A:\\docs\\mine.pdf");
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(ask).toHaveBeenCalledWith(SAVED, "newer");
    expect(await disk.contents("A:\\docs\\mine.pdf")).toEqual(["before", "new"]);
    expect(await disk.commands.fileStamp(SAVED)).toEqual(stamp);
  });

  it("finds a change that comes after the first check", async () => {
    await savedWithNewWork();
    const apply = disk.commands.applyAnnotationsCmd.getMockImplementation()!;
    disk.commands.applyAnnotationsCmd.mockImplementationOnce(async (args) => {
      await disk.changeOutside(SAVED);
      return apply(args);
    });
    await pass(6 * MINUTE);

    expect(await disk.contents(SAVED)).toEqual(["before"]);
    expect(messages()).toHaveLength(1);
  });

  it("two documents with one saved file do not write over each other", async () => {
    draw("from A");
    await manualSave();
    const other = await openPdf("other.pdf");
    draw("from B", other);
    await manualSave(other);
    draw("A again");
    draw("B again", other);
    await pass(60 * MINUTE);

    // The last one that the user saved owns the file.
    expect(await disk.contents(SAVED)).toEqual(["from B", "B again"]);
    expect(hasUnsavedWork(doc)).toBe(true);
    expect(hasUnsavedWork(other)).toBe(false);
    expect(messages()).toHaveLength(1);
  });
});

describe("a timed save that ends late", () => {
  it("does not bring a closed document back", async () => {
    await savedWithNewWork();
    const release = holdTheReplace();
    await pass(6 * MINUTE);
    useDocuments.getState().close(doc);
    release();
    await pass(1_000);

    expect(useDocuments.getState().documents.size).toBe(0);
    expect(disk.baseCopies()).toEqual([]);
    expect(disk.records.size).toBe(0);
    expect(toast).not.toHaveBeenCalled();
  });

  it("does not change a document that Save As moved to another file", async () => {
    await savedWithNewWork();
    const release = holdTheReplace();
    await pass(6 * MINUTE);
    const other = "A:\\docs\\other.pdf";
    fakeBridge.pickSavePath.mockResolvedValue(other);
    const saveAs = saveDocument(doc, { forcePrompt: true });
    await pass(1_000);
    release();
    expect(await saveAs).toEqual({ outcome: "saved" });

    expect(documentOf(doc)).toMatchObject({ savedPath: other, timedSave: undefined });
    expect(await disk.contents(other)).toEqual(["before", "new"]);
    expect(await disk.contents(SAVED)).toEqual(["before", "new"]);
  });

  it("writes nothing when the user discards the work before the file is replaced", async () => {
    await savedWithNewWork();
    let release = () => {};
    const held = new Promise<void>((done) => (release = done));
    const apply = disk.commands.applyAnnotationsCmd.getMockImplementation()!;
    disk.commands.applyAnnotationsCmd.mockImplementationOnce(async (args) => {
      await held;
      return apply(args);
    });
    await pass(6 * MINUTE);
    useAnnotations.getState().clear(doc);
    useDocuments.getState().dropTimedSave(doc);
    release();
    await pass(1_000);

    expect(await disk.contents(SAVED)).toEqual(["before"]);
    expect(disk.records.size).toBe(0);
  });
});

describe("the base copy", () => {
  it.each([
    ["a manual save", async () => (draw("later"), await manualSave())],
    ["the close of the tab", async () => useDocuments.getState().close(doc)],
    ["a discard", async () => useDocuments.getState().dropTimedSave(doc)],
  ])("goes after %s", async (_name, end) => {
    await savedWithNewWork();
    await pass(6 * MINUTE);
    expect(disk.baseCopies()).toHaveLength(1);
    await end();
    await pass(1_000);

    expect(disk.baseCopies()).toEqual([]);
  });

  it("goes only after the record that names it", async () => {
    await savedWithNewWork();
    await pass(6 * MINUTE);
    draw("later");
    await putRecoveryRecord(doc);
    expect(disk.records.get(doc)).toContain("base-copies");
    disk.commands.autosaveDelete.mockResolvedValue(failure("internal", "database is locked"));
    disk.commands.autosavePut.mockResolvedValue(failure("internal", "database is locked"));
    await manualSave();
    await pass(1_000);

    expect(disk.baseCopies()).toHaveLength(1);
  });

  it("a delete that fails is no failed save", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    await savedWithNewWork();
    await pass(6 * MINUTE);
    disk.commands.deleteBaseCopy.mockResolvedValue(failure("io_error", "file_locked"));
    draw("later");
    await manualSave();
    await pass(1_000);

    expect(await disk.contents(SAVED)).toEqual(["before", "new", "later"]);
    expect(toast).not.toHaveBeenCalled();
    expect(console.warn).toHaveBeenCalledTimes(1);
  });
});

it("a stamp that the disk did not give after a save stops the timed save", async () => {
  draw("before");
  const replace = disk.commands.saveDocument.getMockImplementation()!;
  disk.commands.saveDocument.mockImplementationOnce(async (...args) => {
    await replace(...args);
    return ok(null);
  });
  await manualSave();
  draw("new");
  await pass(6 * MINUTE);

  expect(await disk.contents(SAVED)).toEqual(["before"]);
  expect(messages()).toHaveLength(1);
});
