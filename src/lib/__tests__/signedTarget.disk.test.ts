// Plan 177 A5, part R: a file with a digital signature stays as it is, and
// the edits go to a copy. Oracle: controller calls 10, 22, 23, 27 and 28, and
// the brief of part R (not one byte and not the time of the signed file
// changes, no work is lost).
//
// Each test runs on the model in memory and on real PDF files, where Rust
// checks a signature of pyHanko.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { afterAll, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";
import { useSignedTarget, type SignedTargetAnswer } from "@/stores/signedTargetStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/components/ui/toast", () => ({ toast: vi.fn(), ToastAction: "button" }));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { toast } from "@/components/ui/toast";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { FakeDisk, type SaveDisk } from "@/test/saveDisk";
import { waitForDisk } from "@/test/waitForDisk";
import { fileOnDisk } from "../documentFiles";
import {
  commitToolOutput,
  saveDocument,
  saveErrorText,
  saveForms,
  writePendingAnnotationsCopy,
} from "../documentSave";
import { pickTarget } from "../pickTarget";
import { timedSaveNow } from "../timedSave";
import { hasUnsavedWork } from "../unsavedWork";
import { putWatermark } from "../watermark";

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 90, y: 700, contents, icon: "comment", color: [0, 0, 0] };
}

const realDisk = hasRealDisk() ? new RealDisk() : null;
afterAll(() => realDisk?.close());

let testNumber = 0;

describe.each([
  { name: "model in memory", makeDisk: () => new FakeDisk() as SaveDisk },
  ...(realDisk ? [{ name: "real PDF files", makeDisk: () => realDisk as SaveDisk }] : []),
])("a signed file ($name)", ({ makeDisk }) => {
  let disk: SaveDisk;
  /** The signed file that the user opened, and how it was then. */
  let signed: string;
  let original: string;
  /** The names that the user picks for a copy. */
  let copy: string;
  let second: string;

  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    historyStore.setState({ byDoc: {} });
    resetFakeBridge();
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {} });
    useFilledFields.setState({ byDoc: {} });
    useFormDrafts.setState({ byDoc: {} });
    useSignedTarget.setState({ pending: null });
    disk = makeDisk();
    Object.assign(commandFakes, disk.commands);
    vi.clearAllMocks();
    testNumber += 1;
    signed = await disk.addSigned(`signed-${testNumber}.pdf`);
    original = disk.snapshot(signed);
    copy = disk.pathOf(`copy-${testNumber}.pdf`);
    second = disk.pathOf(`second-${testNumber}.pdf`);
    useDocuments.getState().add({ id: signed, path: signed, pageCount: 1, dirty: false });
  });

  const draw = (contents: string) => useAnnotations.getState().add(signed, note(contents));
  const userPicks = (...paths: (string | null)[]) => {
    fakeBridge.pickSavePath.mockReset();
    for (const path of paths) fakeBridge.pickSavePath.mockResolvedValueOnce(path);
  };
  /** Waits for the question about `path` and answers it. */
  async function userAnswers(path: string, answer: SignedTargetAnswer): Promise<void> {
    await waitForDisk(() => expect(useSignedTarget.getState().pending?.path).toBe(path));
    useSignedTarget.getState().pending?.answer(answer);
  }
  const isAsked = () => useSignedTarget.getState().pending !== null;
  const signatureOf = async (path: string) => {
    const state = await disk.commands.signatureState(path);
    return state.status === "ok" ? state.data : state;
  };
  /** Waits for the saves that hold the queue. */
  const queueIsFree = () => writePendingAnnotationsCopy(signed, disk.pathOf("free.pdf"));

  async function putStamp(): Promise<void> {
    const picture = await disk.addPicture(`stamp-${testNumber}.png`);
    const place = { spot: "middle", width: 0.8, angle: 0 } as const;
    const put = await putWatermark(signed, { picture, place, pages: null, opacity: 1 });
    expect(put).toEqual({ outcome: "saved" });
  }

  it("signed_pdf_autosave_writes_copy_not_original", async () => {
    draw("first");
    expect(await timedSaveNow(signed)).toEqual({ outcome: "skipped" });
    userPicks(copy);
    expect(await saveDocument(signed)).toEqual({ outcome: "saved" });

    draw("second");
    expect(await timedSaveNow(signed)).toEqual({ outcome: "saved" });

    expect(await disk.contents(copy)).toEqual(["first", "second"]);
    expect(await signatureOf(copy)).toBe("changed");
    expect(disk.snapshot(signed)).toBe(original);
    expect(isAsked()).toBe(false);
  });

  it("asks for another name when the user picks the signed file", async () => {
    draw("mine");
    userPicks(signed, copy);
    const save = saveDocument(signed);
    await userAnswers(signed, "other-name");

    expect(await save).toEqual({ outcome: "saved" });
    expect(await disk.contents(copy)).toEqual(["mine"]);
    expect(disk.snapshot(signed)).toBe(original);
  });

  it("writes nothing and keeps the work when the user cancels the question", async () => {
    draw("mine");
    userPicks(signed);
    const save = saveDocument(signed);
    await userAnswers(signed, "cancel");

    expect(await save).toEqual({ outcome: "cancelled" });
    expect(hasUnsavedWork(signed)).toBe(true);
    expect(disk.commands.saveDocument).not.toHaveBeenCalled();
    expect(disk.snapshot(signed)).toBe(original);
  });

  it("asks before a tool starts its work", async () => {
    const write = vi.fn(async () => ({ status: "ok" as const }));
    userPicks(signed);
    const run = commitToolOutput(signed, signed, ".ocr", write);
    await userAnswers(signed, "cancel");

    expect(await run).toEqual({ outcome: "cancelled" });
    expect(write).not.toHaveBeenCalled();
  });

  it("asks a Home tool, and gives the other name", async () => {
    userPicks(signed, copy);
    const target = pickTarget({ defaultPath: "merged.pdf" });
    await userAnswers(signed, "other-name");

    expect(await target).toBe(copy);
  });

  it("does not ask about a file with no signature or a new name", async () => {
    const plain = await disk.addPdf(`plain-${testNumber}.pdf`);
    userPicks(plain, copy);

    expect(await pickTarget({ defaultPath: "merged.pdf" })).toBe(plain);
    expect(await pickTarget({ defaultPath: "merged.pdf" })).toBe(copy);
    expect(isAsked()).toBe(false);
  });

  it("saves into the copy of this tab with no question, also with Save As", async () => {
    draw("first");
    userPicks(copy, copy);
    await saveDocument(signed);
    draw("second");
    expect(await saveDocument(signed)).toEqual({ outcome: "saved" });
    draw("third");
    expect(await saveDocument(signed, { forcePrompt: true })).toEqual({ outcome: "saved" });

    expect(await disk.contents(copy)).toEqual(["first", "second", "third"]);
    expect(isAsked()).toBe(false);
  });

  /** Another tab or a Home tool does not know the stamp of the copy. */
  it("asks about the copy of another tab", async () => {
    draw("first");
    userPicks(copy, copy);
    await saveDocument(signed);
    const target = pickTarget({ defaultPath: "merged.pdf" });
    await userAnswers(copy, "cancel");

    expect(await target).toBeNull();
  });

  // The last guard: the front end did not ask, and Rust refuses.
  it("stays when the check before the work gave no answer", async () => {
    draw("mine");
    userPicks(signed);
    disk.commands.signedFileIsKept.mockRejectedValueOnce(new Error("no answer"));
    const result = await saveDocument(signed);

    expect(result.outcome === "failed" && saveErrorText(result.error)).toBe(
      "The file has a digital signature, so PDF Editor does not replace it. " +
        "Save your work under another name.",
    );
    expect(disk.snapshot(signed)).toBe(original);
    expect(hasUnsavedWork(signed)).toBe(true);
    expect(disk.workFiles()).toEqual([]);
  });

  describe("after Undo put the signed content back into the copy", () => {
    let restored: string;

    beforeEach(async () => {
      userPicks(copy);
      await putStamp();
      expect(await signatureOf(copy)).toBe("changed");
      historyStore.getState().undo(signed);
      await queueIsFree();
      expect(await signatureOf(copy)).toBe("unchanged");
      restored = disk.snapshot(copy);
    });

    it("Save asks for a new name and loses nothing", async () => {
      draw("later");
      userPicks(second);
      const save = saveDocument(signed);
      await userAnswers(copy, "other-name");

      expect(await save).toEqual({ outcome: "saved" });
      expect(await disk.contents(second)).toEqual(["later"]);
      expect(fileOnDisk(signed)).toBe(second);
      expect(disk.snapshot(copy)).toBe(restored);
      expect(fakeBridge.pickSavePath).toHaveBeenLastCalledWith(
        expect.objectContaining({ defaultPath: expect.stringMatching(/copy-\d+-2\.pdf$/) }),
      );
    });

    it("the automatic save does not write", async () => {
      draw("later");

      expect(await timedSaveNow(signed)).toEqual({ outcome: "signed" });
      expect(disk.snapshot(copy)).toBe(restored);
      expect(hasUnsavedWork(signed)).toBe(true);
    });

    it("Redo asks for a new name", async () => {
      userPicks(second);
      historyStore.getState().redo(signed);
      await userAnswers(copy, "other-name");

      await waitForDisk(() => expect(fileOnDisk(signed)).toBe(second));
      await queueIsFree();
      expect(await disk.pagePictures(second)).toEqual([1]);
      expect(disk.snapshot(copy)).toBe(restored);
      expect(toast).not.toHaveBeenCalled();
    });

    it("Redo works again after the user cancelled it", async () => {
      historyStore.getState().redo(signed);
      await userAnswers(copy, "cancel");
      historyStore.getState().undo(signed);
      await queueIsFree();
      userPicks(second);
      historyStore.getState().redo(signed);
      await userAnswers(copy, "other-name");

      await waitForDisk(() => expect(fileOnDisk(signed)).toBe(second));
      expect(await disk.pagePictures(second)).toEqual([1]);
      expect(disk.snapshot(copy)).toBe(restored);
    });
  });
});

/** Rust reads no fixture with a signature and a form field, so the model
 * alone shows that the stamp of the last save goes with the values. */
it("the Save button of the Forms panel goes on in the copy of the tab", async () => {
  const disk = new FakeDisk();
  Object.assign(commandFakes, disk.commands);
  resetFakeBridge();
  const doc = await disk.addPdf("form.pdf", true);
  disk.files.get(doc)!.signature = "right";
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useDocuments.getState().add({ id: doc, path: doc, pageCount: 1, dirty: false });
  const { id } = await disk.field(doc);
  const copy = disk.pathOf("copy.pdf");
  fakeBridge.pickSavePath.mockResolvedValue(copy);

  useFormDrafts.getState().setValue(doc, id, "one");
  expect(await saveForms(doc)).toEqual({ outcome: "saved" });
  useFormDrafts.getState().setValue(doc, id, "two");
  expect(await saveForms(doc)).toEqual({ outcome: "saved" });

  expect((await disk.field(copy)).value).toBe("two");
  expect((await disk.field(doc)).value).toBeNull();
  expect(disk.workFiles()).toEqual([]);
});

/** The class of call 27: each save dialog of the app goes through the check.
 * `bridge.ts` opens it for `pickTarget.ts` alone. `ProjectDetail.tsx` saves a
 * project, which is no PDF, and Rust guards that write too. */
it("only pickTarget opens the save dialog for a PDF", () => {
  const files = readdirSync("src", { recursive: true, encoding: "utf8" })
    .map((file) => file.replaceAll("\\", "/"))
    .sort()
    .filter((file) => /\.tsx?$/.test(file) && !/__tests__|^test\//.test(file));
  const filesWith = (text: RegExp) =>
    files.filter((file) => text.test(readFileSync(join("src", file), "utf8")));

  expect(filesWith(/\bpickSavePath\(/)).toEqual(["lib/pickTarget.ts", "tauri/bridge.ts"]);
  expect(filesWith(/import \{[^}]*\bsave\b[^}]*\} from "@tauri-apps\/plugin-dialog"/)).toEqual([
    "components/projects/ProjectDetail.tsx",
    "tauri/bridge.ts",
  ]);
});
