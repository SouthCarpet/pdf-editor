// Plan 177 A5, part C: "Sign with certificate", from the open document to the
// signed file. Oracle: controller calls 37 to 40 (the source of the bytes, a
// cancel that is no error, a new file that is complete or not there) and the
// brief of part C (the open tab stays as it is).
//
// Each test runs on the model in memory and on real PDF files. The command
// that signs is a fake that copies what it gets, so a test sees which bytes
// reach the signature. `commands/certificates_tests.rs` tests the real one.
import { afterAll, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import type { Annotation, SignCopyArgs } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { failure, FakeDisk, ok, type SaveDisk } from "@/test/saveDisk";
import { waitForDisk } from "@/test/waitForDisk";
import { openSigning, type SigningState } from "../signDocument";
import { saveDocument } from "../documentSave";
import { timedSaveNow } from "../timedSave";

function note(contents: string): Annotation {
  return { type: "note", page: 0, x: 90, y: 700, contents, icon: "comment", color: [0, 0, 0] };
}

const ORDER = { certificate: "ab".repeat(32), outOfDateIsFine: false, olderMayBreak: false };

const realDisk = hasRealDisk() ? new RealDisk() : null;
afterAll(() => realDisk?.close());

let testNumber = 0;

describe.each([
  { name: "model in memory", makeDisk: () => new FakeDisk() as SaveDisk },
  ...(realDisk ? [{ name: "real PDF files", makeDisk: () => realDisk as SaveDisk }] : []),
])("a signed copy ($name)", ({ makeDisk }) => {
  let disk: SaveDisk;
  let doc: string;
  /** The name that the user chooses for the signed copy. */
  let target: string;
  let states: SigningState[];

  const signCopyCmd = vi.fn(async ({ input, target: output }: SignCopyArgs) => {
    await disk.commands.applyAnnotationsCmd({
      input,
      output,
      annotations: [],
      replaced: [],
      job_id: "",
    });
    return ok(null);
  });
  const sent = () => signCopyCmd.mock.calls[0]![0];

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
    Object.assign(commandFakes, disk.commands, { signCopyCmd });
    testNumber += 1;
    target = disk.pathOf(`signed-${testNumber}.pdf`);
    fakeBridge.pickSavePath.mockResolvedValue(target);
    doc = await disk.addPdf(`contract-${testNumber}.pdf`, true);
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 1, dirty: false });
    states = [];
  });

  const draw = (contents: string) => useAnnotations.getState().add(doc, note(contents));
  const open = () => openSigning(doc, (state) => states.push(state));
  const last = () => states.at(-1);

  async function savedFile(...items: string[]): Promise<string> {
    const saved = disk.pathOf(`saved-${testNumber}.pdf`);
    fakeBridge.pickSavePath.mockResolvedValueOnce(saved);
    items.forEach(draw);
    expect(await saveDocument(doc)).toEqual({ outcome: "saved" });
    return saved;
  }

  it("signs the file of the tab as it is when nothing is pending", async () => {
    await open().sign(ORDER);
    expect(sent()).toMatchObject({ input: doc, source: doc, target });
    expect(states).toEqual([{ step: "waiting" }, { step: "signed", path: target }]);
  });

  it("signs the saved file when the document has one", async () => {
    const saved = await savedFile("saved");
    await open().sign(ORDER);
    expect(sent()).toMatchObject({ input: saved, source: saved });
    expect(await disk.contents(target)).toEqual(["saved"]);
  });

  it("puts the pending items into the copy before the signature", async () => {
    await savedFile("saved");
    draw("not saved");
    await open().sign(ORDER);
    expect(await disk.contents(target)).toEqual(["saved", "not saved"]);
    expect(disk.workFiles()).toEqual([]);
  });

  it("has the items of the automatic save and the new ones, each one time", async () => {
    await savedFile("saved");
    draw("timed");
    expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
    draw("new");
    await open().sign(ORDER);
    expect(await disk.contents(target)).toEqual(["saved", "timed", "new"]);
  });

  it("signs the file as it is when the automatic save has written every item", async () => {
    const saved = await savedFile("saved");
    draw("timed");
    await timedSaveNow(doc);
    await open().sign(ORDER);
    expect(sent().input).toBe(saved);
    expect(await disk.contents(target)).toEqual(["saved", "timed"]);
  });

  it("leaves out an item that the user took back after the automatic save", async () => {
    await savedFile("saved");
    draw("timed");
    await timedSaveNow(doc);
    const [item] = useAnnotations.getState().byDoc[doc]!;
    useAnnotations.getState().remove(doc, item!.__clientId!);
    await open().sign(ORDER);
    expect(await disk.contents(target)).toEqual(["saved"]);
  });

  it("has the form value that is typed and not saved", async () => {
    const { id } = await disk.field(doc);
    useFormDrafts.getState().setValue(doc, id, "Ján");
    await open().sign(ORDER);
    expect((await disk.field(target)).value).toBe("Ján");
  });

  it("leaves the tab, its pending items, its Undo and its files as they were", async () => {
    const saved = await savedFile("saved");
    draw("new");
    historyStore.getState().push(doc, { label: "add", undo: vi.fn(), redo: vi.fn() });
    const now = () => ({
      document: useDocuments.getState().documents.get(doc),
      active: useDocuments.getState().activeDocId,
      items: useAnnotations.getState().byDoc[doc],
      history: historyStore.getState().byDoc[doc],
      files: [doc, saved].map((file) => disk.snapshot(file)),
    });
    const before = now();

    await open().sign(ORDER);

    expect(now()).toEqual(before);
  });

  it("sends the certificate and what the user agreed to, and names each open file", async () => {
    const saved = await savedFile("saved");
    const other = await disk.addPdf(`other-${testNumber}.pdf`);
    useDocuments.getState().add({ id: other, path: other, pageCount: 1, dirty: false });
    await open().sign({ ...ORDER, outOfDateIsFine: true, olderMayBreak: true });
    expect(sent()).toMatchObject({
      certificate: ORDER.certificate,
      out_of_date_is_fine: true,
      older_may_break: true,
    });
    expect([...sent().keep].sort()).toEqual([doc, saved, other].sort());
  });

  it("offers a name of its own beside the document", async () => {
    await open().sign(ORDER);
    expect(fakeBridge.pickSavePath).toHaveBeenLastCalledWith(
      expect.objectContaining({ defaultPath: doc.replace(/\.pdf$/, ".signed.pdf") })
    );
  });

  it("signs nothing when the user chooses no name", async () => {
    fakeBridge.pickSavePath.mockResolvedValueOnce(null);
    await open().sign(ORDER);
    expect(signCopyCmd).not.toHaveBeenCalled();
    expect(states).toEqual([]);
  });

  it("goes back to the choice with no error when the user closes the PIN window", async () => {
    signCopyCmd.mockResolvedValueOnce(failure("cancelled", "") as never);
    await open().sign(ORDER);
    expect(states).toEqual([{ step: "waiting" }, { step: "choosing" }]);
  });

  it("says why the key did not sign, and the next try works", async () => {
    draw("item");
    signCopyCmd.mockResolvedValueOnce(failure("sign_key_away", "") as never);
    const signing = open();
    await signing.sign(ORDER);
    expect(last()).toMatchObject({ step: "choosing", error: { key: "sign_key_away" } });
    expect(disk.workFiles()).toEqual([]);

    await signing.sign(ORDER);
    expect(last()).toEqual({ step: "signed", path: target });
  });

  it("asks for no signature when the pending items cannot be written", async () => {
    draw("item");
    disk.commands.applyAnnotationsCmd.mockResolvedValueOnce(failure("stamp_picture", "x.png"));
    await open().sign(ORDER);
    expect(last()).toMatchObject({ step: "choosing", error: { key: "stamp_picture" } });
    expect(signCopyCmd).not.toHaveBeenCalled();
    expect(disk.workFiles()).toEqual([]);
  });

  it("starts one signature when the user presses the button two times", async () => {
    const signing = open();
    await Promise.all([signing.sign(ORDER), signing.sign(ORDER)]);
    expect(signCopyCmd).toHaveBeenCalledTimes(1);
  });

  it("cancels the signature and leaves no work file when the tab closes", async () => {
    draw("item");
    let answer = (_result: unknown) => {};
    signCopyCmd.mockReturnValueOnce(new Promise((done) => (answer = done)) as never);
    const signing = open();
    const signed = signing.sign(ORDER);
    await waitForDisk(() => expect(signCopyCmd).toHaveBeenCalled());
    const before = states.length;

    const stopped = signing.stop();
    answer(failure("cancelled", ""));
    await Promise.all([signed, stopped]);

    expect(disk.commands.cancelJob).toHaveBeenCalledWith(sent().job_id);
    expect(disk.workFiles()).toEqual([]);
    expect(states).toHaveLength(before);
  });
});
