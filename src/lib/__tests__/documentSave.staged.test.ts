// Plan 177 A1, fix round 1, findings 3 and 5 (spec 6.8, Safe save): a
// toolbar save with more than one write step (typed form values, then
// annotations) writes every step into a work file and replaces the target
// once. The store marks the document saved, and moves its revision, only
// after that replace. A failure in any step keeps the target and the store
// as they were. A work file that cleanup cannot delete does not change the
// outcome of the save.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Annotation } from "@/bindings";
import i18n from "@/i18n";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { hasDirtyFormDraft, useFormDrafts, type FormPlace } from "@/stores/formDraftStore";
import { useAppStore } from "@/stores/appStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const toastFake = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/toast", () => ({ toast: toastFake }));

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
import { saveDocument } from "../documentSave";

const DOC = "A:\\docs\\form.pdf";
const TARGET = "A:\\docs\\form.annotated.pdf";
const WORK_DIR = "C:\\Users\\me\\AppData\\Roaming\\PdfEditor\\data\\work";
const LOCKED = { key: "io_error", data: { detail: "file_locked" } };
const PLACE: FormPlace = { kind: "text", page_index: 0, rect: [36, 700, 240, 724] };
const NOTE: Annotation = {
  type: "note",
  page: 0,
  x: 0,
  y: 0,
  contents: "hi",
  icon: "comment",
  color: [0, 0, 0],
};

function work(label: string): string {
  return `${WORK_DIR}\\${label}.pdf`;
}

function applicant(value: string | null) {
  return {
    id: "10:0",
    name: "Applicant",
    kind: "text",
    value,
    page_index: 0,
    rect: [36, 700, 240, 724],
    options: [],
    read_only: false,
    required: true,
  };
}

function doc() {
  return useDocuments.getState().documents.get(DOC);
}

/** The `output` of every step command: the target must not be one of them. */
function stepOutputs(): string[] {
  return [
    ...commandFakes.setFormValuesCmd.mock.calls,
    ...commandFakes.applyAnnotationsCmd.mock.calls,
  ].map(([args]) => (args as { output: string }).output);
}

describe("a toolbar save with form values and annotations", () => {
  beforeEach(() => {
    resetFakeBridge();
    vi.clearAllMocks();
    commandFakes.readFormFieldsCmd.mockResolvedValue({ status: "ok", data: [applicant("Alice")] });
    commandFakes.setFormValuesCmd.mockResolvedValue({ status: "ok", data: null });
    commandFakes.applyAnnotationsCmd.mockResolvedValue({ status: "ok", data: [null] });
    commandFakes.autosaveDelete.mockResolvedValue({ status: "ok", data: null });
    commandFakes.workFilePath.mockImplementation(async (label: string) => ({
      status: "ok",
      data: work(label),
    }));
    commandFakes.saveDocument.mockResolvedValue({ status: "ok", data: null });
    commandFakes.deleteWorkFiles.mockResolvedValue({ status: "ok", data: null });
    useAppStore.setState({ defaultSaveFolder: null });
    useFormDrafts.setState({ byDoc: {} });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
    useFormDrafts.getState().setValue(DOC, "10:0", "Bob", PLACE);
    useAnnotations.getState().add(DOC, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(TARGET);
  });

  it("writes each step into a work file and replaces the target once", async () => {
    const result = await saveDocument(DOC);

    expect(stepOutputs()).not.toContain(TARGET);
    expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledWith(
      expect.objectContaining({ input: work("form") }),
    );
    expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1);
    expect(commandFakes.saveDocument).toHaveBeenCalledWith(work("annotations"), TARGET, null);
    expect(doc()?.savedPath).toBe(TARGET);
    expect(doc()?.savedRevision).toBe(1);
    expect(hasDirtyFormDraft(DOC)).toBe(false);
    expect(useAnnotations.getState().byDoc[DOC]).toHaveLength(0);
    expect(commandFakes.deleteWorkFiles).toHaveBeenCalledWith([work("form"), work("annotations")]);
    expect(result).toEqual({ outcome: "saved" });
  });

  it.each([
    ["the form step", () => commandFakes.setFormValuesCmd.mockResolvedValue({ status: "error", error: LOCKED })],
    ["the annotation step", () => commandFakes.applyAnnotationsCmd.mockResolvedValue({ status: "error", error: LOCKED })],
    ["the final replace", () => commandFakes.saveDocument.mockResolvedValue({ status: "error", error: LOCKED })],
  ])("a failure in %s keeps the target and the saved state", async (_step, fail) => {
    fail();

    const result = await saveDocument(DOC);

    expect(stepOutputs()).not.toContain(TARGET);
    expect(doc()?.savedPath).toBeUndefined();
    expect(doc()?.savedRevision ?? 0).toBe(0);
    expect(hasDirtyFormDraft(DOC)).toBe(true);
    expect(useAnnotations.getState().byDoc[DOC]).toHaveLength(1);
    expect(commandFakes.autosaveDelete).not.toHaveBeenCalled();
    expect(commandFakes.deleteWorkFiles).toHaveBeenCalled();
    expect(result).toEqual({ outcome: "failed", error: LOCKED });
  });

  // Finding 5: the save is done; only a work file stays. The result keeps
  // the real outcome, names the cleanup failure apart, and the user gets
  // one short note (the next app start deletes the file).
  it("a refused cleanup keeps the outcome saved and names the cleanup failure", async () => {
    commandFakes.deleteWorkFiles.mockResolvedValue({ status: "error", error: LOCKED });

    const result = await saveDocument(DOC);

    expect(result).toEqual({ outcome: "saved", cleanupError: LOCKED });
    expect(doc()?.savedPath).toBe(TARGET);
    expect(toastFake).toHaveBeenCalledWith(
      expect.objectContaining({ title: i18n.t("workspace:save_toast.work_files_left") }),
    );
  });

  // Fix round 2, finding 1. Behaviour: the replace is done, so the save is
  // done, whatever the cleanup of the work files does. Input: one typed form
  // value and one note; the cleanup call rejects, or returns a refusal.
  // Expected (the brief of fix round 2): outcome saved, the revision moves
  // once, the cleanup failure is a separate `cleanupError`, and the user gets
  // the note about the work files.
  it.each([
    [
      "rejects",
      () => commandFakes.deleteWorkFiles.mockRejectedValue(new Error("ipc closed")),
      { key: "internal", data: { detail: "ipc closed" } },
    ],
    [
      "returns a refusal",
      () => commandFakes.deleteWorkFiles.mockResolvedValue({ status: "error", error: LOCKED }),
      LOCKED,
    ],
  ])("a cleanup that %s after the replace keeps the save", async (_kind, failCleanup, cleanupError) => {
    failCleanup();

    const result = await saveDocument(DOC);

    expect(result).toEqual({ outcome: "saved", cleanupError });
    expect(doc()?.savedPath).toBe(TARGET);
    expect(doc()?.savedRevision).toBe(1);
    expect(hasDirtyFormDraft(DOC)).toBe(false);
    expect(useAnnotations.getState().byDoc[DOC]).toHaveLength(0);
    expect(toastFake).toHaveBeenCalledWith(
      expect.objectContaining({ title: i18n.t("workspace:save_toast.work_files_left") }),
    );
  });

  // Finding 1: a retry must not repeat a change that is on disk. Expected:
  // the second Save finds nothing pending, so each write command and the
  // replace ran once in total, and the revision stays at 1.
  it.each([
    ["rejects", () => commandFakes.deleteWorkFiles.mockRejectedValue(new Error("ipc closed"))],
    [
      "returns a refusal",
      () => commandFakes.deleteWorkFiles.mockResolvedValue({ status: "error", error: LOCKED }),
    ],
  ])("a second Save after a cleanup that %s writes nothing again", async (_kind, failCleanup) => {
    failCleanup();
    await saveDocument(DOC);

    const second = await saveDocument(DOC);

    expect(second).toEqual({ outcome: "saved" });
    expect(commandFakes.setFormValuesCmd).toHaveBeenCalledTimes(1);
    expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledTimes(1);
    expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1);
    expect(doc()?.savedRevision).toBe(1);
  });

  it("a clean cleanup shows no note", async () => {
    await saveDocument(DOC);

    expect(toastFake).not.toHaveBeenCalledWith(
      expect.objectContaining({ title: i18n.t("workspace:save_toast.work_files_left") }),
    );
  });
});
