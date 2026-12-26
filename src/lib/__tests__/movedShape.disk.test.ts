// Plan 177 A4 part S, step 3: a new shape that moves around the saves is in the
// file once, at its new place. The write path is the Rust code of the app and
// the reader is pdf.js. Oracle: the plan ("the file has it once, at the new
// place"). The middle of a border is on the rectangle that the user set.
import { statSync } from "node:fs";
import { afterAll, beforeEach, describe, expect, it, vi, type Mock } from "vitest";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/components/ui/toast", () => ({ toast: vi.fn(), ToastAction: "button" }));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { shape } from "@/test/shapeFixtures";
import { saveDocument } from "../documentSave";
import { timedSaveNow } from "../timedSave";
import { hasUnsavedWork } from "../unsavedWork";

type Rect = [number, number, number, number];
const OLD: Rect = [100, 600, 200, 640];
const NEW: Rect = [300, 500, 400, 540];

const RECTANGLE: Annotation = shape("square", { rect: OLD, border_width: 2 });
const NOTE: Annotation = shape("note");

describe.skipIf(!hasRealDisk())("a new shape that moves around a save", () => {
  let disk: RealDisk;
  let doc: string;
  let saved: string;
  let test = 0;

  /** The rectangles that pdf.js draws from the saved file. */
  function drawn(): number[][] {
    const { transform, annotations } = disk.drawnPages(saved)[0];
    const [scaleX, , , scaleY, left, top] = transform;
    const borders = annotations.flatMap((item) => item.paths).filter(({ stroke }) => stroke === "#ff0000");
    return borders.map(({ points }) => {
      const x = points.map((point) => Math.round((point[0] - left) / scaleX));
      const y = points.map((point) => Math.round((point[1] - top) / scaleY));
      return [Math.min(...x), Math.min(...y), Math.max(...x), Math.max(...y)];
    });
  }
  const add = (item: Annotation) => useAnnotations.getState().add(doc, item);
  const move = (id: string) => useAnnotations.getState().update(doc, id, { rect: NEW });
  const items = () => useAnnotations.getState().byDoc[doc] ?? [];
  async function save(): Promise<void> {
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
  }
  function duringTheWrite(work: () => void): void {
    const command = disk.commands.saveDocument as Mock;
    const run = command.getMockImplementation()!;
    command.mockImplementationOnce((...args) => {
      work();
      return run(...args);
    });
  }

  beforeEach(async () => {
    disk ??= new RealDisk();
    test += 1;
    resetFakeBridge();
    useAnnotations.setState({ byDoc: {} });
    useFormDrafts.setState({ byDoc: {} });
    historyStore.setState({ byDoc: {} });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    Object.assign(commandFakes, disk.commands);
    doc = await disk.addPdf(`moved-${test}.pdf`);
    saved = disk.pathOf(`moved-saved-${test}.pdf`);
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 1, dirty: false });
    fakeBridge.pickSavePath.mockResolvedValue(saved);
    // An automatic save starts after the first manual one.
    add(NOTE);
    await save();
  });
  afterAll(() => disk?.close());

  it("is once at the new place after a timed save, a move and a manual save", async () => {
    const id = add(RECTANGLE);
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
    expect(drawn()).toEqual([OLD]);
    // It stays pending, so the page still draws it from the store.
    expect(items()).toHaveLength(1);

    move(id);
    expect(hasUnsavedWork(doc)).toBe(true);
    await save();
    expect(drawn()).toEqual([NEW]);
    expect(await disk.contents(saved)).toHaveLength(2);
    expect(items()).toEqual([]);
  });

  it("is once at the new place after two timed saves with a move between them", async () => {
    const id = add(RECTANGLE);
    await timedSaveNow(doc);
    move(id);
    await timedSaveNow(doc);
    expect(drawn()).toEqual([NEW]);
    historyStore.getState().undo(doc);
    await timedSaveNow(doc);
    expect(drawn()).toEqual([OLD]);
  });

  it("stays unsaved when it moves while a manual save writes, and the next save moves it", async () => {
    const id = add(RECTANGLE);
    duringTheWrite(() => move(id));
    await save();
    expect(drawn()).toEqual([OLD]);
    // The page hides the saved one, so it shows once.
    expect(items()).toMatchObject([{ rect: NEW, __replaces: expect.anything() }]);

    await save();
    expect(drawn()).toEqual([NEW]);
    expect(await disk.contents(saved)).toHaveLength(2);
  });

  // Each write starts from the base copy, so the streams of the last save are
  // not in it.
  it("does not grow the file with the appearance of the earlier saves", async () => {
    const id = add(RECTANGLE);
    await timedSaveNow(doc);
    const first = statSync(saved).size;
    for (const rect of [NEW, OLD, NEW, OLD]) {
      useAnnotations.getState().update(doc, id, { rect });
      expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
    }
    expect(drawn()).toEqual([OLD]);
    expect(statSync(saved).size).toBe(first);
  });

  it.each([
    ["a shape", RECTANGLE],
    ["a note", NOTE],
  ])("in a signed document %s stays unsaved, as a text does", async (_name, item) => {
    const id = add(item);
    (disk.commands.signedFileIsKept as Mock).mockResolvedValueOnce({ status: "ok", data: true });
    const outcome = await timedSaveNow(doc);
    expect(outcome).not.toEqual({ outcome: "saved" });
    expect(hasUnsavedWork(doc)).toBe(true);
    expect(items().map((one) => one.__clientId)).toEqual([id]);
  });
});
