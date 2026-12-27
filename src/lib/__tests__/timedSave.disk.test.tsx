// Plan 177 A3 P4, mechanisms M8, M9 and M11: what the user's file holds after
// timed saves, manual saves, an undo and a crash. Every test reads the saved
// file again. Oracle: the P4 section of the plan (the timed save writes the
// base copy, the pending items and the typed values; the next manual save
// starts from the base copy) and the brief of P4.
//
// Each test runs on the model in memory and on real PDF files through the
// Rust write path (`src/test/realDisk.ts`).
import { afterAll, beforeEach, describe, expect, it, vi, type Mock } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations, type ClientAnnotation } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/components/ui/toast", () => ({ toast: vi.fn(), ToastAction: "button" }));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { FakeDisk, type SaveDisk } from "@/test/saveDisk";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { DocumentAutosave } from "@/components/workspace/DocumentAutosave";
import {
  commitToolOutput,
  saveDocument,
  saveForms,
  writePendingAnnotationsCopy,
} from "../documentSave";
import { workingSource } from "../documentFiles";
import { beginGesture } from "../gesture";
import { putRecoveryRecord } from "../recoveryRecord";
import { timedSaveNow } from "../timedSave";
import { hasUnsavedWork } from "../unsavedWork";

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 90, y: 700, contents, icon: "comment", color: [0, 0, 0] };
}

const TEXT = {
  type: "free_text",
  page: 0,
  rect: [90, 600, 200, 624],
  contents: "Peter",
  style: {
    font_family: "Helvetica",
    font_postscript_name: "Helvetica",
    size_pt: 12,
    bold: false,
    italic: false,
    underline: false,
    strikethrough: false,
    color: [0, 0, 0],
    background: null,
    align: "left",
    vertical_align: "top",
    letter_spacing: 0,
    line_height_multiplier: 1.2,
  },
  background_fill: null,
  border_color: [0, 0, 0],
  border_width: 0,
  auto_resize: false,
} satisfies Annotation;

const documentOf = (path: string) => useDocuments.getState().documents.get(path);
const itemsOf = (path: string) => useAnnotations.getState().byDoc[path] ?? [];

/** Closes nothing: the app stops and starts again with empty stores. */
function crash(): void {
  cleanup();
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useAnnotations.setState({ byDoc: {} });
  useFilledFields.setState({ byDoc: {} });
  useFormDrafts.setState({ byDoc: {} });
  historyStore.setState({ byDoc: {} });
}

const realDisk = hasRealDisk() ? new RealDisk() : null;
afterAll(() => realDisk?.close());

let testNumber = 0;

describe.each([
  { name: "model in memory", makeDisk: () => new FakeDisk() as SaveDisk },
  ...(realDisk ? [{ name: "real PDF files", makeDisk: () => realDisk as SaveDisk }] : []),
])("the saved file ($name)", ({ makeDisk }) => {
  let disk: SaveDisk;
  /** The open document. */
  let doc: string;
  /** The file that the first manual save makes. */
  let saved: string;

  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    resetFakeBridge();
    crash();
    disk = makeDisk();
    Object.assign(commandFakes, disk.commands);
    testNumber += 1;
    saved = disk.pathOf(`saved-${testNumber}.pdf`);
    doc = await openPdf();
  });

  async function openPdf(withField = false): Promise<string> {
    const kind = withField ? "form" : "page";
    const path = await disk.addPdf(`${kind}-${testNumber}.pdf`, withField);
    openAgain(path);
    return path;
  }

  function openAgain(path: string): void {
    useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false });
  }

  const draw = (contents: string) => useAnnotations.getState().add(doc, note(contents));

  function change(id: string, contents: string): void {
    useAnnotations.setState((state) => ({
      byDoc: {
        ...state.byDoc,
        [doc]: state.byDoc[doc].map((item) =>
          item.__clientId === id ? ({ ...item, contents } as ClientAnnotation) : item,
        ),
      },
    }));
  }

  /** The first save asks for a path; a later one writes over that file. */
  async function manualSave(path = saved): Promise<void> {
    fakeBridge.pickSavePath.mockResolvedValue(path);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
  }

  /** Runs `work` at the start of the next `step`, so in the middle of a save. */
  function during(step: "applyAnnotationsCmd" | "saveDocument", work: () => void): void {
    const command: Mock = disk.commands[step];
    const run = command.getMockImplementation()!;
    command.mockImplementationOnce((...args) => {
      work();
      return run(...args);
    });
  }

  async function timedSave(): Promise<void> {
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
  }

  // M8, false alarm: without a timed save all works as before.
  it("two manual saves with no timed save hold each item once", async () => {
    draw("first");
    await manualSave();
    draw("second");
    await manualSave();

    expect(await disk.contents(saved)).toEqual(["first", "second"]);
    expect(itemsOf(doc)).toEqual([]);
  });

  // M8, missed case.
  it("a drawing changed between two timed saves is in the file once after a manual save", async () => {
    draw("before");
    await manualSave();
    const id = draw("drawing v1");
    await timedSave();
    expect(await disk.contents(saved)).toEqual(["before", "drawing v1"]);
    change(id, "drawing v2");
    await timedSave();
    expect(await disk.contents(saved)).toEqual(["before", "drawing v2"]);
    // Nothing is unsaved now, so this Save has nothing to do.
    await manualSave();
    expect(await disk.contents(saved)).toEqual(["before", "drawing v2"]);
    change(id, "drawing v3");
    await manualSave();

    expect(await disk.contents(saved)).toEqual(["before", "drawing v3"]);
    expect(itemsOf(doc)).toEqual([]);
    expect(documentOf(doc)?.timedSave).toBeUndefined();
  });

  // The brief: "An object number of the base copy must never be used on the
  // saved file, or the save removes a wrong object".
  it("an edit of a saved item replaces only that item, through timed and manual saves", async () => {
    draw("keep");
    const id = draw("edit me");
    // The edit comes while the save writes, so it names the saved object.
    during("saveDocument", () => change(id, "edited once"));
    await manualSave();
    expect(itemsOf(doc)[0].__replaces).toBeDefined();

    await timedSave();
    expect(await disk.contents(saved)).toEqual(["keep", "edited once"]);
    change(id, "edited twice");
    draw("new");
    await timedSave();
    await manualSave();

    expect(await disk.contents(saved)).toEqual(["keep", "edited twice", "new"]);
  });

  it.each(["applyAnnotationsCmd", "saveDocument"] as const)(
    "a change during the %s of a timed save stays unsaved, and the next one writes it",
    async (step) => {
      draw("before");
      await manualSave();
      const id = draw("v1");
      during(step, () => change(id, "v2"));
      await timedSave();
      expect(await disk.contents(saved)).toEqual(["before", "v1"]);
      expect(hasUnsavedWork(doc)).toBe(true);

      await timedSave();
      expect(await disk.contents(saved)).toEqual(["before", "v2"]);
      expect(hasUnsavedWork(doc)).toBe(false);
    },
  );

  it("a value typed during a timed save stays unsaved, and the next one writes it", async () => {
    doc = await openPdf(true);
    draw("first");
    await manualSave();
    const { id } = await disk.field(saved);
    const type = (value: string) => useFormDrafts.getState().setValue(doc, id, value);
    type("Ann");
    during("saveDocument", () => type("Anna"));
    await timedSave();
    expect((await disk.field(saved)).value).toBe("Ann");
    expect(hasUnsavedWork(doc)).toBe(true);

    await timedSave();
    expect((await disk.field(saved)).value).toBe("Anna");
    expect(hasUnsavedWork(doc)).toBe(false);
  });

  // M9, false alarm.
  it("a timed save of a document with no change writes nothing", async () => {
    draw("first");
    await manualSave();
    const before = await disk.commands.fileStamp(saved);

    expect(await timedSaveNow(doc)).toEqual({ outcome: "skipped" });
    expect(await disk.commands.fileStamp(saved)).toEqual(before);
    expect(documentOf(doc)?.timedSave).toBeUndefined();
  });

  // M9, missed case, both ways to save after the undo.
  it("an undo of the only item is unsaved, and the next timed save takes it out", async () => {
    draw("before");
    await manualSave();
    draw("oops");
    await timedSave();
    expect(hasUnsavedWork(doc)).toBe(false);
    historyStore.getState().undo(doc);

    expect(hasUnsavedWork(doc)).toBe(true);
    await timedSave();
    expect(await disk.contents(saved)).toEqual(["before"]);
    expect(hasUnsavedWork(doc)).toBe(false);
  });

  it("an undo of the only item, then Save, takes it out of the file", async () => {
    draw("before");
    await manualSave();
    draw("oops");
    await timedSave();
    historyStore.getState().undo(doc);
    await manualSave();

    expect(await disk.contents(saved)).toEqual(["before"]);
    expect(hasUnsavedWork(doc)).toBe(false);
  });

  it("autosave_to_file_keeps_undo_and_items", async () => {
    draw("before");
    await manualSave();
    draw("one");
    draw("two");
    const items = itemsOf(doc);
    await timedSave();

    expect(itemsOf(doc)).toBe(items);
    historyStore.getState().undo(doc);
    expect(itemsOf(doc)).toHaveLength(1);
    historyStore.getState().redo(doc);
    expect(itemsOf(doc)).toHaveLength(2);
    expect(hasUnsavedWork(doc)).toBe(false);
  });

  // Plan 177 A4, N5: the drag over the colour wheel goes on while the timer
  // saves. The pointer is down all the time, so it stays one step of Undo.
  it("a timed save in the middle of a drag keeps the drag as one step", async () => {
    draw("first save");
    await manualSave();
    const id = useAnnotations.getState().add(doc, TEXT);
    const colorOf = () => (itemsOf(doc).find((item) => item.__clientId === id) as typeof TEXT).style.color;
    const drag = (color: [number, number, number]) =>
      useAnnotations.getState().update(doc, id, { style: { ...TEXT.style, color } });

    beginGesture();
    drag([0.5, 0, 0]);
    await timedSave();
    drag([1, 0, 0]);
    window.dispatchEvent(new Event("pointerup"));

    expect(colorOf()).toEqual([1, 0, 0]);
    expect(hasUnsavedWork(doc)).toBe(true);
    historyStore.getState().undo(doc);
    expect(colorOf()).toEqual([0, 0, 0]);
    historyStore.getState().redo(doc);
    expect(colorOf()).toEqual([1, 0, 0]);
  });

  it("a timed save writes a typed form value, and a second value replaces it", async () => {
    doc = await openPdf(true);
    draw("first");
    await manualSave();
    const { id } = await disk.field(saved);
    useFormDrafts.getState().setValue(doc, id, "Ann");
    await timedSave();
    expect((await disk.field(saved)).value).toBe("Ann");
    useFormDrafts.getState().setValue(doc, id, "Bob");
    expect(hasUnsavedWork(doc)).toBe(true);
    await timedSave();
    await manualSave();

    expect((await disk.field(saved)).value).toBe("Bob");
    expect(await disk.contents(saved)).toEqual(["first"]);
    expect(hasUnsavedWork(doc)).toBe(false);
  });

  // The button writes the values alone. After a timed save that would take
  // the drawing out of the file.
  it("the Save button of the Forms panel keeps the items of a timed save", async () => {
    doc = await openPdf(true);
    draw("first");
    await manualSave();
    draw("timed");
    await timedSave();
    const { id } = await disk.field(saved);
    useFormDrafts.getState().setValue(doc, id, "Ann");
    expect(await saveForms(doc)).toEqual({ outcome: "saved" });

    expect((await disk.field(saved)).value).toBe("Ann");
    expect(await disk.contents(saved)).toEqual(["first", "timed"]);
    expect(hasUnsavedWork(doc)).toBe(false);
  });

  // M11, false alarm.
  it("no recovery record stays when the timed save holds all the work", async () => {
    draw("before");
    await manualSave();
    draw("one");
    await putRecoveryRecord(doc);
    await timedSave();

    expect(await disk.commands.autosaveGet(doc)).toEqual({ status: "ok", data: null });
  });

  // M11, missed case, on the path of the user: the saved file is the opened
  // one, so a restore onto it would hold each item two times.
  it("a crash after a timed save and a change restores each item once", async () => {
    draw("before");
    await manualSave(doc);
    draw("one");
    await timedSave();
    draw("two");
    await putRecoveryRecord(doc);
    crash();

    openAgain(doc);
    render(<DocumentAutosave path={doc} />);
    await userEvent.click(await screen.findByRole("button", { name: "Restore" }));
    expect(itemsOf(doc).map((item) => "contents" in item && item.contents)).toEqual([
      "one",
      "two",
    ]);
    await manualSave(doc);

    expect(await disk.contents(doc)).toEqual(["before", "one", "two"]);
  });

  it("a tool save after a timed save keeps the pending items in the file", async () => {
    draw("before");
    await manualSave();
    draw("one");
    await timedSave();
    fakeBridge.pickSavePath.mockResolvedValue(saved);
    // The tool adds a text of its own to the file that the app works on.
    const tool = await commitToolOutput(doc, doc, ".edited", async (output) => {
      const input = workingSource(doc);
      const args = { input, output, annotations: [note("tool")], replaced: [], job_id: "" };
      const written = await disk.commands.applyAnnotationsCmd(args);
      return written.status === "ok" ? { status: "ok" } : written;
    });

    expect(tool).toEqual({ outcome: "saved" });
    expect(await disk.contents(saved)).toEqual(["before", "tool", "one"]);
    expect(hasUnsavedWork(doc)).toBe(false);
    await manualSave();
    draw("two");
    await manualSave();
    expect(await disk.contents(saved)).toEqual(["before", "tool", "one", "two"]);
  });

  it("a print copy after a timed save holds each item once", async () => {
    draw("before");
    await manualSave();
    draw("one");
    await timedSave();
    const print = disk.pathOf(`print-${testNumber}.pdf`);

    expect(await writePendingAnnotationsCopy(doc, print)).toMatchObject({ ok: true });
    expect(await disk.contents(print)).toEqual(["before", "one"]);
  });

  it("Save As after a timed save writes the new file and leaves the old one as it was", async () => {
    draw("before");
    await manualSave();
    draw("one");
    await timedSave();
    draw("two");
    const other = disk.pathOf(`other-${testNumber}.pdf`);
    fakeBridge.pickSavePath.mockResolvedValue(other);

    expect(await saveDocument(doc, { forcePrompt: true })).toEqual({ outcome: "saved" });
    expect(await disk.contents(other)).toEqual(["before", "one", "two"]);
    expect(await disk.contents(saved)).toEqual(["before", "one"]);
  });

  describe("when the base copy is gone", () => {
    const removeBaseCopy = () => disk.remove(documentOf(doc)!.timedSave!.basePath);

    it("Save stops and changes nothing, and Save As loses nothing", async () => {
      draw("before");
      await manualSave();
      const changed = draw("one");
      const removed = draw("two");
      await timedSave();
      await removeBaseCopy();
      change(changed, "one v2");
      useAnnotations.getState().remove(doc, removed);
      draw("three");

      const save = await saveDocument(doc);
      expect(save).toMatchObject({ outcome: "failed", error: { key: "base_copy_missing" } });
      expect(await disk.contents(saved)).toEqual(["before", "one", "two"]);
      expect(itemsOf(doc)).toHaveLength(2);

      const other = disk.pathOf(`other-${testNumber}.pdf`);
      fakeBridge.pickSavePath.mockResolvedValue(other);
      expect(await saveDocument(doc, { forcePrompt: true })).toEqual({ outcome: "saved" });
      expect(await disk.contents(other)).toEqual(["before", "one v2", "three"]);
      expect(hasUnsavedWork(doc)).toBe(false);
    });

    it("Save As puts back a form value that the user took back", async () => {
      doc = await openPdf(true);
      const { id } = await disk.field(doc);
      const place = { kind: "text", page_index: 0, rect: [100, 600, 240, 622] } as never;
      useFormDrafts.getState().setValue(doc, id, "saved", place);
      await manualSave();
      useFormDrafts.getState().setValue(doc, id, "timed", place);
      await timedSave();
      await removeBaseCopy();
      useFormDrafts.getState().setValue(doc, id, "saved", place);

      const other = disk.pathOf(`other-${testNumber}.pdf`);
      fakeBridge.pickSavePath.mockResolvedValue(other);
      expect(await saveDocument(doc, { forcePrompt: true })).toEqual({ outcome: "saved" });
      expect((await disk.field(other)).value).toBe("saved");
    });

    it("Save As stops when an item names an object that only the base copy had", async () => {
      draw("before");
      await manualSave();
      draw("one");
      await timedSave();
      await removeBaseCopy();
      const object = { object: 9_999, generation: 0 };
      useAnnotations.getState().add(doc, { ...note("edit"), __replaces: object });
      const other = disk.pathOf(`other-${testNumber}.pdf`);
      fakeBridge.pickSavePath.mockResolvedValue(other);

      const save = await saveDocument(doc, { forcePrompt: true });
      expect(save).toMatchObject({ outcome: "failed", error: { key: "base_copy_missing" } });
      expect(disk.exists(other)).toBe(false);
      expect(itemsOf(doc)).toHaveLength(2);
    });
  });
});
