// Plan 177 A5, part F: "Save to send", from the open document to the new
// file. Oracle: controller call 13 (a new file with the pending items; the
// open tab, its pending items and its saved path stay) and the brief of part
// F (the target is no open file; a cancel and a closed tab leave no file).
//
// Each test runs on the model in memory and on real PDF files. The two flat
// copy commands are fakes that write what they get, so a test sees which
// items reach mutool. `commands/flatten_tests.rs` tests the real ones.
import { afterAll, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import type { Annotation, FlatCopyArgs, FlattenReport, SignCopyArgs } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage?: (message: unknown) => void;
  },
}));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { failure, FakeDisk, ok, type SaveDisk } from "@/test/saveDisk";
import { waitForDisk } from "@/test/waitForDisk";
import { startFlatCopy, type FlatCopyState } from "../flatCopy";
import { saveDocument } from "../documentSave";
import { timedSaveNow } from "../timedSave";

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 90, y: 700, contents, icon: "comment", color: [0, 0, 0] };
}

const REPORT = { items: [], notes: [] } as unknown as FlattenReport;
const NO_WISHES = { withoutNotes: false, signatureMayGo: false };
const ORDER = { certificate: "ab".repeat(32), outOfDateIsFine: true, olderMayBreak: false };

const realDisk = hasRealDisk() ? new RealDisk() : null;
afterAll(() => realDisk?.close());

let testNumber = 0;

describe.each([
  { name: "model in memory", makeDisk: () => new FakeDisk() as SaveDisk },
  ...(realDisk ? [{ name: "real PDF files", makeDisk: () => realDisk as SaveDisk }] : []),
])("a copy to send ($name)", ({ makeDisk }) => {
  let disk: SaveDisk;
  let doc: string;
  /** The name that the user chooses for the copy. */
  let target: string;
  let states: FlatCopyState[];

  const copyFile = (input: string, output: string) =>
    disk.commands.applyAnnotationsCmd({ input, output, annotations: [], replaced: [], job_id: "" });

  const flat = {
    makeFlatCopyCmd: vi.fn(async ({ input }: FlatCopyArgs, _stages: unknown) => {
      const path = await disk.commands.workFilePath("flat-copy");
      if (path.status === "error") return path;
      await copyFile(input, path.data);
      return ok({ path: path.data, report: REPORT });
    }),
    saveFlatCopyCmd: vi.fn(async (copy: string, output: string, _keep: string[]) => {
      await copyFile(copy, output);
      return ok(null);
    }),
    signCopyCmd: vi.fn(async ({ input, target: output }: SignCopyArgs) => {
      await copyFile(input, output);
      return ok(null);
    }),
  };

  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    historyStore.setState({ byDoc: {} });
    resetFakeBridge();
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {} });
    useFilledFields.setState({ byDoc: {} });
    useFormDrafts.setState({ byDoc: {} });
    disk = makeDisk();
    vi.clearAllMocks();
    Object.assign(commandFakes, disk.commands, flat);
    testNumber += 1;
    target = disk.pathOf(`sent-${testNumber}.pdf`);
    fakeBridge.pickSavePath.mockResolvedValue(target);
    doc = await disk.addPdf(`contract-${testNumber}.pdf`, true);
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 1, dirty: false });
    states = [];
  });

  const draw = (contents: string) => useAnnotations.getState().add(doc, note(contents));
  const start = () => startFlatCopy(doc, NO_WISHES, (state) => states.push(state));
  const last = () => states.at(-1);

  async function send(): Promise<void> {
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("ready"));
    await run.save(null);
    await run.stop();
  }

  async function savedFile(...items: string[]): Promise<string> {
    const saved = disk.pathOf(`saved-${testNumber}.pdf`);
    fakeBridge.pickSavePath.mockResolvedValueOnce(saved);
    items.forEach(draw);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    return saved;
  }

  it("has the items that are not saved yet", async () => {
    draw("not saved");
    await send();
    expect(await disk.contents(target)).toEqual(["not saved"]);
    expect(last()).toEqual({ step: "saved", path: target });
  });

  it("has the items of the saved file", async () => {
    await savedFile("saved");
    await send();
    expect(await disk.contents(target)).toEqual(["saved"]);
  });

  it("has the saved items, those of the automatic save and the new ones, each one time", async () => {
    await savedFile("saved");
    draw("timed");
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
    draw("new");
    await send();
    expect(await disk.contents(target)).toEqual(["saved", "timed", "new"]);
  });

  it("has the form value that is typed and not saved", async () => {
    const { id } = await disk.field(doc);
    useFormDrafts.getState().setValue(doc, id, "Ján");
    await send();
    expect((await disk.field(target)).value).toBe("Ján");
  });

  it("leaves the tab, its pending items, its Undo and its files as they were", async () => {
    const saved = await savedFile("saved");
    draw("new");
    historyStore.getState().push(doc, { label: "add", undo: vi.fn(), redo: vi.fn() });
    const before = {
      document: useDocuments.getState().documents.get(doc),
      active: useDocuments.getState().activeDocId,
      items: useAnnotations.getState().byDoc[doc],
      history: historyStore.getState().byDoc[doc],
      files: [doc, saved].map((file) => disk.snapshot(file)),
    };

    await send();

    expect({
      document: useDocuments.getState().documents.get(doc),
      active: useDocuments.getState().activeDocId,
      items: useAnnotations.getState().byDoc[doc],
      history: historyStore.getState().byDoc[doc],
      files: [doc, saved].map((file) => disk.snapshot(file)),
    }).toEqual(before);
    expect(disk.workFiles()).toEqual([]);
  });

  it("tells Rust each open file and its original, so the copy replaces none", async () => {
    const saved = await savedFile("saved");
    const other = await disk.addPdf(`other-${testNumber}.pdf`);
    useDocuments.getState().add({ id: other, path: other, pageCount: 1, dirty: false });
    await send();
    const keep = flat.saveFlatCopyCmd.mock.calls[0]?.[2] ?? [];
    expect([...keep].sort()).toEqual([doc, saved, other].sort());
  });

  it("asks Rust about the file of the tab, not about the work file", async () => {
    const saved = await savedFile("saved");
    await send();
    const args = flat.makeFlatCopyCmd.mock.calls[0]?.[0];
    expect(args?.source).toBe(saved);
  });

  it("offers a name of its own beside the document", async () => {
    await send();
    expect(fakeBridge.pickSavePath).toHaveBeenLastCalledWith(
      expect.objectContaining({ defaultPath: doc.replace(/\.pdf$/, ".to-send.pdf") }),
    );
  });

  it("keeps the finished copy when the user chooses no name, and saves it later", async () => {
    draw("item");
    fakeBridge.pickSavePath.mockResolvedValueOnce(null);
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("ready"));
    await run.save(null);
    expect(last()?.step).toBe("ready");
    await run.save(null);
    await run.stop();
    expect(await disk.contents(target)).toEqual(["item"]);
  });

  it("shows why the name cannot be used, and the next name works", async () => {
    flat.saveFlatCopyCmd.mockResolvedValueOnce(failure("flat_target_open", "") as never);
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("ready"));
    await run.save(null);
    expect(last()).toMatchObject({ step: "ready", error: { key: "flat_target_open" } });
    await run.save(null);
    expect(last()).toEqual({ step: "saved", path: target });
    await run.stop();
  });

  it("stops with the cause when the pending items cannot be written", async () => {
    draw("item");
    disk.commands.applyAnnotationsCmd.mockResolvedValueOnce(failure("stamp_picture", "x.png"));
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("failed"));
    expect(last()).toMatchObject({ error: { key: "stamp_picture" } });
    expect(flat.makeFlatCopyCmd).not.toHaveBeenCalled();
    await run.stop();
    expect(disk.workFiles()).toEqual([]);
  });

  it("shows an error when a command gives no answer", async () => {
    flat.makeFlatCopyCmd.mockRejectedValueOnce(new Error("ipc closed"));
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("failed"));
    expect(last()).toMatchObject({ error: { key: "internal", data: { detail: "ipc closed" } } });
    await run.stop();
  });

  it("leaves no file when it stops while Rust makes the copy", async () => {
    draw("item");
    const write = flat.makeFlatCopyCmd.getMockImplementation()!;
    let release = () => {};
    const held = new Promise<void>((done) => (release = done));
    flat.makeFlatCopyCmd.mockImplementationOnce(async (args, stages) => {
      await held;
      return write(args, stages);
    });
    const run = start();
    await waitForDisk(() => expect(flat.makeFlatCopyCmd).toHaveBeenCalled());

    const stopped = run.stop();
    // Rust was done before the cancel, so it still gives a finished copy.
    release();
    await stopped;

    const { job_id } = flat.makeFlatCopyCmd.mock.calls[0]![0];
    expect(disk.commands.cancelJob).toHaveBeenCalledWith(job_id);
    expect(disk.workFiles()).toEqual([]);
    expect(states).toEqual([]);
  });

  it("starts no copy when it stops while the pending items are written", async () => {
    const run = start();
    await run.stop();
    expect(flat.makeFlatCopyCmd).not.toHaveBeenCalled();
    expect(disk.workFiles()).toEqual([]);
  });

  it("cancels again at the first message of Rust, because Rust did not know the job before", async () => {
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("ready"));
    const [{ job_id }, stages] = flat.makeFlatCopyCmd.mock.calls[0]!;
    await run.stop();
    disk.commands.cancelJob.mockClear();
    (stages as { onmessage: (stage: string) => void }).onmessage("reading");
    expect(disk.commands.cancelJob).toHaveBeenCalledWith(job_id);
  });

  // Controller calls 14 and 37. The signature reads the finished copy, and no
  // command touches the target before it or after it.
  it("save_to_send_signs_last", async () => {
    draw("item");
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("ready"));
    const made = await flat.makeFlatCopyCmd.mock.results[0]!.value;
    await run.save(ORDER);
    await run.stop();

    expect(flat.saveFlatCopyCmd).not.toHaveBeenCalled();
    expect(flat.signCopyCmd).toHaveBeenCalledTimes(1);
    expect(flat.signCopyCmd.mock.calls[0]![0]).toMatchObject({
      input: made.data.path,
      source: doc,
      target,
      keep: [doc],
      certificate: ORDER.certificate,
      out_of_date_is_fine: true,
      older_may_break: false,
    });
    expect(await disk.contents(target)).toEqual(["item"]);
    expect(states.slice(-2)).toEqual([{ step: "signing" }, { step: "saved", path: target }]);
    expect(disk.workFiles()).toEqual([]);
  });

  it("leaves no unsigned copy when the signature fails, and says why", async () => {
    flat.signCopyCmd.mockResolvedValueOnce(failure("sign_key_away", "") as never);
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("ready"));
    await run.save(ORDER);
    expect(last()).toMatchObject({ step: "ready", error: { key: "sign_key_away" } });
    expect(flat.saveFlatCopyCmd).not.toHaveBeenCalled();
    expect(disk.exists(target)).toBe(false);
    await run.stop();
  });

  it("keeps the finished copy with no error when the user closes the PIN window", async () => {
    flat.signCopyCmd.mockResolvedValueOnce(failure("cancelled", "") as never);
    const run = start();
    await waitForDisk(() => expect(last()?.step).toBe("ready"));
    await run.save(ORDER);
    expect(last()).toEqual({ step: "ready", report: REPORT });
    expect(flat.saveFlatCopyCmd).not.toHaveBeenCalled();
    await run.stop();
  });
});
