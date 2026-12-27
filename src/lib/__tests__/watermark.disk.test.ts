// Plan 177 A5, part S: the watermark, from the click to the saved file.
// Oracle: controller calls 7, 17 and 19 and the brief of part S (the pending
// items are in the file one time, Undo brings the page back, Print and
// Compare show the new page, a step that fails changes no file).
//
// Each test runs on the model in memory and on real PDF files. On the real
// files Rust draws the watermark, and pdf.js counts the pictures of the page.
import { afterAll, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/components/ui/toast", () => ({ toast: vi.fn(), ToastAction: "button" }));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { toast } from "@/components/ui/toast";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { failure, FakeDisk, type SaveDisk } from "@/test/saveDisk";
import { waitForDisk } from "@/test/waitForDisk";
import { fileOnDisk, workingSource } from "../documentFiles";
import { commitToolOutput, saveDocument, writePendingAnnotationsCopy } from "../documentSave";
import { timedSaveNow } from "../timedSave";
import { putWatermark } from "../watermark";

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 90, y: 700, contents, icon: "comment", color: [0, 0, 0] };
}

const PLACE = { spot: "middle", width: 0.8, angle: 45 } as const;
const NONE = [0, 0, 0];
const ALL = [1, 1, 1];

const realDisk = hasRealDisk() ? new RealDisk() : null;
afterAll(() => realDisk?.close());

let testNumber = 0;

describe.each([
  { name: "model in memory", makeDisk: () => new FakeDisk() as SaveDisk },
  ...(realDisk ? [{ name: "real PDF files", makeDisk: () => realDisk as SaveDisk }] : []),
])("a watermark ($name)", ({ makeDisk }) => {
  let disk: SaveDisk;
  let doc: string;
  /** The file that the user picks for the result. */
  let picked: string;
  let picture: string;
  /** The copies of the tests before this one, which share the real folder. */
  let oldCopies: string[];

  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    // The copies of the test before this one go with its history.
    historyStore.setState({ byDoc: {} });
    resetFakeBridge();
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {} });
    useFilledFields.setState({ byDoc: {} });
    useFormDrafts.setState({ byDoc: {} });
    disk = makeDisk();
    Object.assign(commandFakes, disk.commands);
    vi.clearAllMocks();
    oldCopies = disk.baseCopies();
    testNumber += 1;
    picture = await disk.addPicture(`stamp-${testNumber}.png`);
    picked = disk.pathOf(`picked-${testNumber}.pdf`);
    fakeBridge.pickSavePath.mockResolvedValue(picked);
    doc = await disk.addScan(`text-${testNumber}.pdf`, ["text", "text", "text"]);
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 3, dirty: false });
  });

  const draw = (contents: string) => useAnnotations.getState().add(doc, note(contents));
  const put = (pages: number[] | null = null) =>
    putWatermark(doc, { picture, place: PLACE, pages, opacity: 0.25 });
  const undo = () => historyStore.getState().undo(doc);
  const redo = () => historyStore.getState().redo(doc);
  const copies = () => disk.baseCopies().filter((copy) => !oldCopies.includes(copy));
  const undoLabels = () =>
    (historyStore.getState().byDoc[doc]?.undo ?? []).map((entry) => entry.label);
  /** Waits for the swaps and the timed saves that hold the queue. */
  const queueIsFree = () => writePendingAnnotationsCopy(doc, disk.pathOf("free.pdf"));

  /** The user's file after the first save, with one item that only a timed
   * save wrote. */
  async function savedAndTimed(): Promise<void> {
    draw("saved");
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    draw("timed");
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
  }

  it("is on the pages that the user chose, and the first file stays as it was", async () => {
    expect(await put([1, 3])).toEqual({ outcome: "saved" });
    expect(await disk.pagePictures(picked)).toEqual([1, 0, 1]);
    expect(await disk.pagePictures(doc)).toEqual(NONE);
    expect(disk.workFiles()).toEqual([]);
  });

  it("leaves the pending items in the file one time", async () => {
    await savedAndTimed();
    expect(await put()).toEqual({ outcome: "saved" });
    expect(await disk.pagePictures(picked)).toEqual(ALL);
    expect(await disk.contents(picked)).toEqual(["saved", "timed"]);

    draw("later");
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(await disk.pagePictures(picked)).toEqual(ALL);
    expect(await disk.contents(picked)).toEqual(["saved", "timed", "later"]);
  });

  it("goes with Undo and comes back with Redo, and the pending items stay", async () => {
    await savedAndTimed();
    await put();

    undo();
    await queueIsFree();
    expect(await disk.pagePictures(picked)).toEqual(NONE);
    expect(await disk.contents(picked)).toEqual(["saved", "timed"]);
    expect(await disk.pagePictures(workingSource(doc))).toEqual(NONE);

    redo();
    await queueIsFree();
    expect(await disk.pagePictures(picked)).toEqual(ALL);
    expect(await disk.contents(picked)).toEqual(["saved", "timed"]);
    expect(toast).not.toHaveBeenCalled();
  });

  it("goes step by step when there are two", async () => {
    await put();
    await put([2]);
    expect(await disk.pagePictures(picked)).toEqual([1, 2, 1]);

    undo();
    undo();
    await queueIsFree();
    expect(await disk.pagePictures(picked)).toEqual(NONE);

    redo();
    await queueIsFree();
    expect(await disk.pagePictures(picked)).toEqual(ALL);
  });

  it("shows in a print and in the file that Compare reads", async () => {
    draw("pending");
    await put();
    const printed = disk.pathOf(`printed-${testNumber}.pdf`);
    expect(await writePendingAnnotationsCopy(doc, printed)).toMatchObject({ ok: true });
    expect(await disk.pagePictures(printed)).toEqual(ALL);
    expect(await disk.contents(printed)).toEqual(["pending"]);
    expect(fileOnDisk(doc)).toBe(picked);
    expect(await disk.pagePictures(fileOnDisk(doc))).toEqual(ALL);
  });

  // The missed case of the version check: Undo would take the work of the
  // second tool out of the file.
  it("stays when another tool saved the file after it", async () => {
    await put();
    const copy = () =>
      commitToolOutput(doc, doc, ".edited", (output) =>
        disk.commands.applyAnnotationsCmd({
          input: workingSource(doc),
          output,
          annotations: [note("of the tool")],
          replaced: [],
          job_id: "",
        })
      );
    expect(await copy()).toEqual({ outcome: "saved" });

    undo();
    await queueIsFree();
    expect(await disk.pagePictures(picked)).toEqual(ALL);
    expect(await disk.contents(picked)).toEqual(["of the tool"]);
    expect(toast).toHaveBeenCalledWith(
      expect.objectContaining({
        title: "This step is not possible: the file was saved again after it.",
      })
    );
  });

  it("goes at the second try when a program held the file at the first", async () => {
    await put();
    disk.commands.saveDocument.mockResolvedValueOnce(failure("io_error", "file_locked"));
    undo();
    await queueIsFree();
    expect(await disk.pagePictures(picked)).toEqual(ALL);
    expect(toast).toHaveBeenCalledTimes(1);

    redo();
    undo();
    await queueIsFree();
    expect(await disk.pagePictures(picked)).toEqual(NONE);
    expect(toast).toHaveBeenCalledTimes(1);
  });

  it("goes also when the user draws at once after Undo", async () => {
    await put();
    undo();
    draw("new");
    await queueIsFree();
    expect(await disk.pagePictures(picked)).toEqual(NONE);
    expect(toast).not.toHaveBeenCalled();
    await waitForDisk(() => expect(copies()).toEqual([]));
  });

  it("leaves no copy after the document closes", async () => {
    await put();
    expect(copies()).toHaveLength(1);
    useDocuments.getState().close(doc);
    await waitForDisk(() => expect(copies()).toEqual([]));
  });

  it.each(["makeBaseCopy", "stampPagesCmd", "saveDocument"] as const)(
    "changes nothing when the disk is full at %s",
    async (step) => {
      disk.commands[step].mockResolvedValueOnce(failure("io_error", "disk_full") as never);
      expect(await put()).toEqual({
        outcome: "failed",
        error: { key: "io_error", data: { detail: "disk_full" } },
      });
      expect(disk.exists(picked)).toBe(false);
      expect(fileOnDisk(doc)).toBe(doc);
      expect(undoLabels()).toEqual([]);
      expect([...disk.workFiles(), ...copies()]).toEqual([]);
    }
  );

  it("changes nothing when the picture left the library", async () => {
    const gone = { picture: disk.pathOf("gone.png"), place: PLACE, pages: null, opacity: 0.25 };
    const result = await putWatermark(doc, gone);
    expect(result).toMatchObject({ outcome: "failed", error: { key: "picture_missing" } });
    expect(disk.exists(picked)).toBe(false);
  });

  it("writes nothing for a document that closed before its turn", async () => {
    let release = () => {};
    const gate = new Promise<void>((done) => (release = done));
    const save = disk.commands.saveDocument.getMockImplementation()!;
    disk.commands.saveDocument.mockImplementationOnce(async (...args) => {
      await gate;
      return save(...args);
    });
    const first = put([1]);
    await waitForDisk(() => expect(disk.commands.saveDocument).toHaveBeenCalled());
    fakeBridge.pickSavePath.mockResolvedValue(disk.pathOf(`second-${testNumber}.pdf`));
    const second = put([2]);
    useDocuments.getState().close(doc);
    release();

    // The first one was at work, so the file that the user picked is whole.
    expect(await first).toEqual({ outcome: "saved" });
    expect(await second).toEqual(expect.objectContaining({ outcome: "cancelled" }));
    expect(await disk.pagePictures(picked)).toEqual([1, 0, 0]);
    expect(disk.exists(disk.pathOf(`second-${testNumber}.pdf`))).toBe(false);
    expect(undoLabels()).toEqual([]);
    expect(copies()).toEqual([]);
  });
});
