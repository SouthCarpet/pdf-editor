// Plan 177 A6, controller call 33: a tool, a Pipeline or another program
// replaces the file of an open tab. Oracle: the call (the tab never writes over
// the newer file without a question, and the work stays until the user
// decides) and the invariants I2 and I3.
//
// Each test runs on the model in memory and on real PDF files through the
// Rust write path (`src/test/realDisk.ts`).
import { afterAll, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";
import { useSignedTarget } from "@/stores/signedTargetStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/components/ui/toast", () => ({ toast: vi.fn(), ToastAction: "button" }));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { failure, FakeDisk, ok, type SaveDisk } from "@/test/saveDisk";
import { waitForDisk } from "@/test/waitForDisk";
import { startBaseCopyCleanup } from "../fileAutosave";
import { workingSource } from "../documentFiles";
import { commitToolOutput, saveDocument, type SaveResult } from "../documentSave";
import { checkFile, fileToShow, startOlderVersions } from "../fileNews";
import { runInSaveQueue } from "../saveQueue";
import { timedSaveNow } from "../timedSave";
import { hasUnsavedWork } from "../unsavedWork";

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 90, y: 700, contents, icon: "comment", color: [0, 0, 0] };
}

type Answer = "cancel" | "other-name" | "replace";

const realDisk = hasRealDisk() ? new RealDisk() : null;
afterAll(() => realDisk?.close());

let testNumber = 0;

describe.each([
  { name: "model in memory", makeDisk: () => new FakeDisk() as SaveDisk },
  ...(realDisk ? [{ name: "real PDF files", makeDisk: () => realDisk as SaveDisk }] : []),
])("the file of a tab that something replaced ($name)", ({ makeDisk }) => {
  let disk: SaveDisk;
  /** The open document, and the file that its first save makes. */
  let doc: string;
  let saved: string;
  /** Each question about a newer file, by the path in it. */
  let asked: string[];
  let answer: Answer;

  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    resetFakeBridge();
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {} });
    useFilledFields.setState({ byDoc: {} });
    useFormDrafts.setState({ byDoc: {} });
    historyStore.setState({ byDoc: {} });
    useSignedTarget.setState({ pending: null });
    disk = makeDisk();
    Object.assign(commandFakes, disk.commands);
    testNumber += 1;
    doc = await disk.addPdf(`replaced-${testNumber}.pdf`);
    saved = disk.pathOf(`replaced-${testNumber}-saved.pdf`);
    await open(doc);
    asked = [];
    answer = "cancel";
  });
  beforeEach(() =>
    useSignedTarget.subscribe(({ pending }) => {
      if (!pending) return;
      asked.push(pending.path);
      queueMicrotask(() => pending.answer(answer as never));
    }),
  );

  // As `Layout` starts them.
  beforeEach(() => {
    const stops = [startOlderVersions(), startBaseCopyCleanup()];
    return () => {
      useDocuments.getState().close(doc);
      stops.forEach((stop) => stop());
    };
  });

  async function open(path: string): Promise<void> {
    const stamp = await disk.commands.fileStamp(path);
    const savedStamp = stamp.status === "ok" ? stamp.data : null;
    useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false, savedStamp });
  }

  const draw = (contents: string) => useAnnotations.getState().add(doc, note(contents));
  const userPicks = (...paths: string[]) => {
    fakeBridge.pickSavePath.mockReset();
    fakeBridge.pickSavePath.mockResolvedValue(null);
    for (const path of paths) fakeBridge.pickSavePath.mockResolvedValueOnce(path);
  };

  async function firstSave(contents: string): Promise<void> {
    draw(contents);
    userPicks(saved);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
  }

  /** What a tool, a step of the Pipeline or another program does: a new file
   * takes the place of the old one. */
  async function replaceOutside(path: string): Promise<void> {
    const made = disk.pathOf(`made-by-a-tool-${testNumber}.pdf`);
    const args = { input: path, output: made, annotations: [note("newer")], replaced: [], job_id: "" };
    expect((await disk.commands.applyAnnotationsCmd(args)).status).toBe("ok");
    expect((await disk.commands.saveDocument(made, path, null)).status).toBe("ok");
  }

  /** Each way of a save that can end at the file of the tab. */
  const WAYS: Record<string, () => Promise<SaveResult>> = {
    Save: () => saveDocument(doc),
    "Save as, with the same name": () => {
      userPicks(saved);
      return saveDocument(doc, { forcePrompt: true });
    },
    "the result of a tool, with the same name": () => {
      userPicks(saved);
      return commitToolOutput(doc, saved, ".organized", async (output) => {
        await disk.commands.applyAnnotationsCmd({
          input: doc,
          output,
          annotations: [note("tool")],
          replaced: [],
          job_id: "",
        });
        return { status: "ok" };
      });
    },
  };

  it.each(Object.keys(WAYS))(
    "a_tab_never_saves_over_a_newer_file_without_a_question: %s",
    async (way) => {
      await firstSave("old");
      draw("unsaved");
      // After a timed save the tab starts from an older copy, so a save would
      // write the old content back.
      expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
      await replaceOutside(saved);
      draw("later");
      const newer = disk.snapshot(saved);

      const result = await WAYS[way]();

      expect(disk.snapshot(saved)).toBe(newer);
      expect(asked).toEqual([saved]);
      expect(result.outcome).toBe("cancelled");
      expect(hasUnsavedWork(doc)).toBe(true);
    },
  );

  const tab = () => useDocuments.getState().documents.get(doc);
  const items = () => (useAnnotations.getState().byDoc[doc] ?? []).length;
  /** Waits for the copy of the file from before the unsaved work. */
  const olderCopyIsThere = () =>
    waitForDisk(() => expect(disk.commands.makeBaseCopy).toHaveBeenCalledWith(doc));

  it("a tab with nothing unsaved reads the newer file, and asks nothing later", async () => {
    await firstSave("old");
    await replaceOutside(saved);
    const before = tab()!;

    await checkFile(doc);

    // The viewer, the panels and Compare read again when these two change.
    expect(tab()!.savedRevision).toBe(before.savedRevision! + 1);
    expect(useDocuments.getState().saveCount).toBeGreaterThan(1);
    expect(tab()!.fileNews).toBeUndefined();
    expect(workingSource(doc)).toBe(saved);
    draw("more");
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(await disk.contents(saved)).toEqual(["old", "newer", "more"]);
    expect(asked).toEqual([]);
  });

  it("the items of a timed save that the newer file holds are not drawn a second time", async () => {
    await firstSave("old");
    draw("timed");
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
    await replaceOutside(saved);

    await checkFile(doc);

    expect(await disk.contents(workingSource(doc))).toEqual(["old", "timed", "newer"]);
    expect(items()).toBe(0);
  });

  it("the saves of the tab itself are no news", async () => {
    await firstSave("one");
    await checkFile(doc);
    draw("two");
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
    const { savedRevision } = tab()!;
    await checkFile(doc);

    expect(tab()).toMatchObject({ savedRevision, fileNews: undefined });
    expect(items()).toBe(1);
    draw("three");
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(asked).toEqual([]);
  });

  // The tab was never saved, so no timed save made a copy.
  it("unsaved work stays with its older version, and a new file holds both", async () => {
    draw("mine");
    await olderCopyIsThere();
    await replaceOutside(doc);
    const newer = disk.snapshot(doc);

    await checkFile(doc);

    expect(tab()!.fileNews).toBe("changed");
    expect(await disk.contents(await fileToShow(doc))).toEqual([]);
    expect(historyStore.getState().byDoc[doc]!.undo).toHaveLength(1);
    userPicks(saved);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(await disk.contents(saved)).toEqual(["mine"]);
    expect(disk.snapshot(doc)).toBe(newer);
    expect(tab()!.fileNews).toBeUndefined();
  });

  it("a click on Save as a new file goes to a new name, and the newer file stays", async () => {
    await firstSave("old");
    draw("mine");
    await replaceOutside(saved);
    const newer = disk.snapshot(saved);
    answer = "other-name";
    const other = disk.pathOf(`other-${testNumber}.pdf`);
    userPicks(other);

    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });

    // The name in the dialog is not the one of the newer file.
    expect(fakeBridge.pickSavePath).toHaveBeenLastCalledWith(
      expect.objectContaining({ defaultPath: saved.replace(".pdf", "-2.pdf") }),
    );
    expect(disk.snapshot(saved)).toBe(newer);
    expect(await disk.contents(other)).toContain("mine");
  });

  it("the newer file goes only when the user says so", async () => {
    await firstSave("old");
    draw("mine");
    await waitForDisk(() => expect(disk.commands.makeBaseCopy).toHaveBeenCalledWith(saved));
    await replaceOutside(saved);
    answer = "replace";

    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });

    expect(asked).toEqual([saved]);
    expect(await disk.contents(saved)).toEqual(["old", "mine"]);
  });

  it("a timed save waits for the user and says why", async () => {
    await firstSave("old");
    draw("mine");
    await replaceOutside(saved);
    const newer = disk.snapshot(saved);

    const result = await timedSaveNow(doc);

    expect(result).toMatchObject({
      outcome: "failed",
      error: { key: "io_error", data: { detail: "target_changed" } },
    });
    expect(disk.snapshot(saved)).toBe(newer);
    expect(tab()!.fileNews).toBe("changed");
    expect(items()).toBe(1);
  });

  it("the work of a file that is gone goes into a new file", async () => {
    draw("mine");
    await olderCopyIsThere();
    await disk.remove(doc);
    await checkFile(doc);

    expect(tab()!.fileNews).toBe("gone");
    userPicks(saved);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(await disk.contents(saved)).toEqual(["mine"]);
  });

  it("a disk that comes back is no news any more", async () => {
    await firstSave("old");
    draw("mine");
    vi.mocked(disk.commands.fileStamp).mockResolvedValueOnce(failure("file_not_found", saved));
    await checkFile(doc);
    expect(tab()!.fileNews).toBe("gone");

    await checkFile(doc);

    expect(tab()!.fileNews).toBeUndefined();
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    expect(await disk.contents(saved)).toEqual(["old", "mine"]);
  });

  it("a file with the same time and another size is a newer file", async () => {
    await firstSave("old");
    draw("mine");
    const { size_bytes, modified_ms } = tab()!.savedStamp!;
    vi.mocked(disk.commands.fileStamp).mockResolvedValueOnce(
      ok({ size_bytes: size_bytes + 1, modified_ms }),
    );

    await checkFile(doc);

    expect(tab()!.fileNews).toBe("changed");
  });

  it("the page comes at once while OCR holds the queue", async () => {
    let free = () => {};
    void runInSaveQueue(doc, () => new Promise<void>((resolve) => (free = resolve)));

    expect(await fileToShow(doc)).toBe(doc);

    free();
  });

  it("the copy of the older version goes after a save and with the tab", async () => {
    const before = disk.baseCopies().length;
    draw("one");
    await waitForDisk(() => expect(disk.baseCopies()).toHaveLength(before + 1));
    userPicks(saved);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    await waitForDisk(() => expect(disk.baseCopies()).toHaveLength(before));
    draw("two");
    await waitForDisk(() => expect(disk.baseCopies()).toHaveLength(before + 1));

    useDocuments.getState().close(doc);

    await waitForDisk(() => expect(disk.baseCopies()).toHaveLength(before));
  });
});
