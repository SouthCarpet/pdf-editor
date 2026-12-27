// Plan 177 A4, part O, N9 and N10: OCR of the open document, from the click
// to the saved file. Oracle: the plan (the words are in the same tab, a
// second run skips the done pages, a run that ends early changes no file,
// the pending work is in the file once) and the state table of the brief.
//
// Each test runs on the model in memory and on real PDF files. On the real
// files the page choice, the text layer and the saves are the Rust code of
// the app, and pdf.js reads the result (`src/test/realDisk.ts`).
import { afterAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { Annotation } from "@/bindings";
import { useAnnotations, type ClientAnnotation } from "@/stores/annotationsStore";
import { useAppStore } from "@/stores/appStore";
import { useDocuments } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";
import { useOcrRuns } from "@/stores/ocrRunStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/components/ui/toast", () => ({ toast: vi.fn(), ToastAction: "button" }));
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage = () => {};
  },
}));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { failure, FakeDisk, type SaveDisk } from "@/test/saveDisk";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { TYPED } from "@/test/scanPdf";
import { waitForDisk } from "@/test/waitForDisk";
import { fileOnDisk } from "../documentFiles";
import {
  cancelDocumentOcr,
  runDocumentOcr,
  stopOcrOfClosedDocuments,
  type OcrRequest,
} from "../documentOcr";
import { commitToolOutput, saveDocument } from "../documentSave";
import { timedSaveNow } from "../timedSave";
import { hasUnsavedWork } from "../unsavedWork";

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 90, y: 700, contents, icon: "comment", color: [0, 0, 0] };
}

const REQUEST: OcrRequest = {
  engine: "tesseract",
  languages: ["eng"],
  dpi: 300,
  psm: 3,
  pages: "image_pages",
};
const PAGES = ["text", "scan", "scan"] as const;
const READ = [TYPED, "ocr page 2", "ocr page 3"];

const itemsOf = (doc: string) => useAnnotations.getState().byDoc[doc] ?? [];
const ocrOf = (doc: string) => useOcrRuns.getState().byDoc[doc];

const realDisk = hasRealDisk() ? new RealDisk() : null;
afterAll(() => realDisk?.close());

let testNumber = 0;

describe.each([
  { name: "model in memory", makeDisk: () => new FakeDisk() as SaveDisk },
  ...(realDisk ? [{ name: "real PDF files", makeDisk: () => realDisk as SaveDisk }] : []),
])("OCR of the open document ($name)", ({ makeDisk }) => {
  let disk: SaveDisk;
  let doc: string;
  /** The file that the user picks for the result. */
  let picked: string;

  beforeEach(async () => {
    resetFakeBridge();
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {} });
    useFilledFields.setState({ byDoc: {} });
    useFormDrafts.setState({ byDoc: {} });
    historyStore.setState({ byDoc: {} });
    useOcrRuns.setState(useOcrRuns.getInitialState(), true);
    useAppStore.setState({ ocrLanguage: null });
    disk = makeDisk();
    Object.assign(commandFakes, disk.commands);
    vi.clearAllMocks();
    testNumber += 1;
    picked = disk.pathOf(`picked-${testNumber}.pdf`);
    fakeBridge.pickSavePath.mockResolvedValue(picked);
    doc = await openScan();
  });

  async function openScan(withField = false): Promise<string> {
    const kind = withField ? "form" : "scan";
    const path = await disk.addScan(`${kind}-${testNumber}.pdf`, PAGES, withField);
    useDocuments.getState().add({ id: path, path, pageCount: PAGES.length, dirty: false });
    return path;
  }

  const draw = (contents: string) => useAnnotations.getState().add(doc, note(contents));
  const ocr = (request: Partial<OcrRequest> = {}) => runDocumentOcr(doc, { ...REQUEST, ...request });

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

  async function savedAndTimed(first: string, timed: string): Promise<string> {
    draw(first);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    const id = draw(timed);
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
    return id;
  }

  /** Holds the next run after Rust has read the pages. */
  function holdOcr() {
    const read = disk.commands.ocrPdfCmd.getMockImplementation()!;
    let release = () => {};
    const gate = new Promise<void>((done) => (release = done));
    disk.commands.ocrPdfCmd.mockImplementationOnce(async (...args) => {
      const answer = await read(...args);
      await gate;
      return answer;
    });
    return {
      release,
      reading: () => waitForDisk(() => expect(ocrOf(doc)).toMatchObject({ reading: true })),
    };
  }

  // ---- N9 ----

  it("n9_the_words_are_in_the_same_tab_and_a_second_run_skips_the_done_pages", async () => {
    await ocr();

    expect([...useDocuments.getState().documents.keys()]).toEqual([doc]);
    expect(useDocuments.getState().activeDocId).toBe(doc);
    expect(fileOnDisk(doc)).toBe(picked);
    expect(await disk.pageTexts(picked)).toEqual(READ);
    expect(await disk.pageTexts(doc)).toEqual([TYPED, "", ""]);
    expect(ocrOf(doc)).toMatchObject({
      kind: "done",
      result: { pages_processed: 2, skipped_pages: 1 },
    });

    const before = await disk.commands.fileStamp(picked);
    await ocr();
    expect(ocrOf(doc)).toMatchObject({ kind: "failed", error: { key: "ocr_no_image_page" } });
    expect(await disk.commands.fileStamp(picked)).toEqual(before);
    expect(await disk.pageTexts(picked)).toEqual(READ);
  });

  it("this page reads that page only", async () => {
    await ocr({ pages: { page: 1 } });

    expect(await disk.pageTexts(picked)).toEqual([TYPED, "ocr page 2", ""]);
  });

  it("n9_a_run_that_does_not_end_leaves_the_picked_file_and_the_tab_as_they_were", async () => {
    const stopWatch = stopOcrOfClosedDocuments();
    const endings: Record<string, () => void> = {
      cancel: () => cancelDocumentOcr(doc),
      close: () => useDocuments.getState().close(doc),
    };
    for (const end of Object.values(endings)) {
      await disk.addScan(`picked-${testNumber}.pdf`, ["text"]);
      const held = holdOcr();
      const run = ocr();
      await held.reading();
      end();
      held.release();
      await run;

      expect(ocrOf(doc)).toBeUndefined();
      expect(await disk.pageTexts(picked)).toEqual([TYPED]);
      expect(disk.workFiles()).toEqual([]);
      expect(disk.commands.saveDocument).not.toHaveBeenCalled();
      expect(fileOnDisk(doc)).toBe(doc);
    }
    stopWatch();
  });

  it.each([
    ["a page that fails", "ocrPdfCmd", "ocr_page_failed"],
    ["a full disk at the replace", "saveDocument", "disk_full"],
  ] as const)("%s stops the run and leaves the picked file as it was", async (_name, step, key) => {
    await disk.addScan(`picked-${testNumber}.pdf`, ["text"]);
    disk.commands[step].mockImplementationOnce(async () => failure(key, ""));
    draw("pending");

    await ocr();

    expect(ocrOf(doc)).toMatchObject({ kind: "failed", error: { key } });
    expect(await disk.pageTexts(picked)).toEqual([TYPED]);
    expect(disk.workFiles()).toEqual([]);
    expect(fileOnDisk(doc)).toBe(doc);
    expect(itemsOf(doc)).toHaveLength(1);
  });

  it("a command that does not answer is a failed run, not a run for ever", async () => {
    disk.commands.ocrPdfCmd.mockRejectedValueOnce(new Error("no answer"));
    await ocr();

    expect(ocrOf(doc)).toMatchObject({ kind: "failed", error: { key: "internal" } });
    expect(disk.workFiles()).toEqual([]);
  });

  it("a second request during a run does nothing", async () => {
    const held = holdOcr();
    const first = ocr();
    await held.reading();
    await ocr({ pages: { page: 2 } });
    held.release();
    await first;

    expect(disk.commands.ocrPdfCmd).toHaveBeenCalledTimes(1);
    expect(fakeBridge.pickSavePath).toHaveBeenCalledTimes(1);
    expect(await disk.pageTexts(picked)).toEqual(READ);
  });

  // ---- N10 ----

  it("n10_the_pending_items_and_a_drawing_made_during_the_run_are_still_there", async () => {
    draw("before");
    const held = holdOcr();
    const run = ocr();
    await held.reading();
    draw("during");
    held.release();
    await run;

    expect(itemsOf(doc)).toHaveLength(2);
    expect(hasUnsavedWork(doc)).toBe(true);
    expect(await disk.contents(picked)).toEqual([]);
    historyStore.getState().undo(doc);
    expect(itemsOf(doc)).toHaveLength(1);
    historyStore.getState().redo(doc);

    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(await disk.contents(picked)).toEqual(["before", "during"]);
    expect(await disk.pageTexts(picked)).toEqual(READ);
  });

  it("n10_a_save_during_the_run_waits_and_writes_the_text_layer_and_the_items", async () => {
    const held = holdOcr();
    const run = ocr();
    await held.reading();
    draw("item");
    const save = saveDocument(doc);
    await waitForDisk(() => expect(useOcrRuns.getState().waitingSaves[doc]).toBe(1));
    expect(disk.commands.applyAnnotationsCmd).not.toHaveBeenCalled();
    held.release();
    await run;

    expect(await save).toEqual({ outcome: "saved" });
    expect(useOcrRuns.getState().waitingSaves[doc]).toBe(0);
    expect(await disk.pageTexts(picked)).toEqual(READ);
    expect(await disk.contents(picked)).toEqual(["item"]);
  });

  it("Cancel lets a waiting Save go on at once", async () => {
    const held = holdOcr();
    const run = ocr();
    await held.reading();
    draw("item");
    const save = saveDocument(doc);
    cancelDocumentOcr(doc);
    expect(disk.commands.cancelJob).toHaveBeenCalledTimes(1);
    held.release();
    await run;

    expect(await save).toEqual({ outcome: "saved" });
    expect(await disk.contents(picked)).toEqual(["item"]);
    expect(await disk.pageTexts(picked)).toEqual([TYPED, "", ""]);
  });

  it("a run after a timed save reads the base copy, and each item is in the file once", async () => {
    await savedAndTimed("first", "timed");
    const base = useDocuments.getState().documents.get(doc)!.timedSave!.basePath;

    await ocr();

    expect(disk.commands.ocrPdfCmd.mock.calls[0][0].input).toBe(base);
    expect(await disk.pageTexts(picked)).toEqual(READ);
    expect(await disk.contents(picked)).toEqual(["first", "timed"]);
    expect(hasUnsavedWork(doc)).toBe(false);

    historyStore.getState().undo(doc);
    draw("last");
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
    expect(await disk.contents(picked)).toEqual(["first", "last"]);
    draw("more");
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(await disk.contents(picked)).toEqual(["first", "last", "more"]);
    expect(await disk.pageTexts(picked)).toEqual(READ);
  });

  it("a timed save during the run waits and does not fail", async () => {
    await savedAndTimed("first", "timed");
    const held = holdOcr();
    const run = ocr();
    await held.reading();
    draw("during");
    const timed = timedSaveNow(doc);
    // The user did not ask for it, so the card does not speak of it.
    expect(useOcrRuns.getState().waitingSaves[doc] ?? 0).toBe(0);
    held.release();
    await run;

    expect((await timed).outcome).not.toBe("failed");
    expect(await disk.contents(picked)).toEqual(["first", "timed", "during"]);
    expect(await disk.pageTexts(picked)).toEqual(READ);
  });

  it("an edit of a saved item still replaces only that item after the run", async () => {
    draw("keep");
    const id = draw("edit me");
    const save = disk.commands.saveDocument.getMockImplementation()!;
    disk.commands.saveDocument.mockImplementationOnce((...args) => {
      // The edit comes while the save writes, so it names the saved object.
      change(id, "edited");
      return save(...args);
    });
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(itemsOf(doc)[0].__replaces).toBeDefined();

    await ocr();
    expect(await disk.contents(picked)).toEqual(["keep", "edit me"]);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(await disk.contents(picked)).toEqual(["keep", "edited"]);
    expect(await disk.pageTexts(picked)).toEqual(READ);
  });

  it("a typed form value stays typed, and the next save writes it", async () => {
    doc = await openScan(true);
    const { id } = await disk.field(doc);
    useFormDrafts.getState().setValue(doc, id, "Ann");
    await ocr();
    expect((await disk.field(picked)).value ?? "").toBe("");
    expect(hasUnsavedWork(doc)).toBe(true);

    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect((await disk.field(picked)).value).toBe("Ann");
    expect(await disk.pageTexts(picked)).toEqual(READ);
  });

  // ---- The request ----

  it("a closed file dialog runs nothing and shows nothing", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(null);
    await ocr();

    expect(disk.commands.ocrPdfCmd).not.toHaveBeenCalled();
    expect(ocrOf(doc)).toBeUndefined();
    expect(useAppStore.getState().ocrLanguage).toBeNull();
  });

  it("keeps the languages of the run for the next one, and offers a name with .ocr", async () => {
    await ocr({ languages: ["slk", "eng"] });

    expect(useAppStore.getState().ocrLanguage).toBe("slk+eng");
    expect(disk.commands.ocrPdfCmd.mock.calls[0][0].options.language).toBe("slk+eng");
    expect(fakeBridge.pickSavePath).toHaveBeenCalledWith(
      expect.objectContaining({ defaultPath: doc.replace(/\.pdf$/, ".ocr.pdf") }),
    );
  });
});

describe("OCR of the open document", () => {
  it.runIf(realDisk !== null)("Edit Text lists the words of the saved file", async () => {
    const disk = realDisk!;
    Object.assign(commandFakes, disk.commands);
    const doc = await disk.addScan("edit-text.pdf", PAGES);
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 3, dirty: false });
    fakeBridge.pickSavePath.mockResolvedValue(disk.pathOf("edit-text.ocr.pdf"));
    await runDocumentOcr(doc, REQUEST);

    const pages = (await disk.textRuns(fileOnDisk(doc))).map(([page]) => page);
    expect(new Set(pages)).toEqual(new Set([0, 1, 2]));
  });

  // The page on the screen can change while OCR runs.
  it("a Cancel that comes before Rust knows the run is sent again", async () => {
    const disk = new FakeDisk();
    Object.assign(commandFakes, disk.commands);
    const doc = await disk.addScan("early.pdf", PAGES);
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 3, dirty: false });
    fakeBridge.pickSavePath.mockResolvedValue(disk.pathOf("early.ocr.pdf"));
    const read = disk.commands.ocrPdfCmd.getMockImplementation()!;
    disk.commands.ocrPdfCmd.mockImplementationOnce((...args) => {
      cancelDocumentOcr(doc);
      return read(...args);
    });
    await runDocumentOcr(doc, REQUEST);

    expect(disk.commands.cancelJob).toHaveBeenCalledTimes(2);
    expect(disk.exists(disk.pathOf("early.ocr.pdf"))).toBe(false);
  });

  // The brief: a signed document gets the same answer as the other tools.
  it("a signed document is saved as by the other tools", async () => {
    const outcomes = [];
    for (const tool of ["ocr", "edit"]) {
      const disk = new FakeDisk();
      Object.assign(commandFakes, disk.commands);
      const doc = await disk.addScan(`${tool}-signed.pdf`, PAGES);
      disk.files.get(doc)!.signature = "right";
      useDocuments.getState().add({ id: doc, path: doc, pageCount: 3, dirty: false });
      const target = disk.pathOf(`${tool}-signed.out.pdf`);
      fakeBridge.pickSavePath.mockResolvedValue(target);
      if (tool === "ocr") await runDocumentOcr(doc, REQUEST);
      else {
        await commitToolOutput(doc, doc, ".edited", async (output) => {
          disk.files.set(output, disk.files.get(doc)!);
          return { status: "ok" };
        });
      }
      outcomes.push([fileOnDisk(doc) === target, disk.exists(target), disk.workFiles()]);
    }
    expect(outcomes[0]).toEqual([true, true, []]);
    expect(outcomes[1]).toEqual(outcomes[0]);
  });
});
