// Plan 177 A1, task 3 (spec 6.8, Safe save): Edit Text, OCR and Organize
// commit their result through one path. The tool writes into an app work
// file, `saveDocument` puts it at the chosen path (atomic in Rust), the open
// tab follows the saved file, and the work file is deleted in every case.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useDocuments } from "@/stores/documentStore";
import { useAppStore } from "@/stores/appStore";
import i18n from "@/i18n";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const toastFake = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/toast", () => ({ toast: toastFake }));

const commandFakes = vi.hoisted(() => ({
  workFilePath: vi.fn(),
  deleteWorkFiles: vi.fn(),
  saveDocument: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import {
  commitToolOutput,
  saveDocument,
  saveErrorMessageKey,
  toastSaveFailure,
} from "../documentSave";

const DOC = "A:\\docs\\contract.pdf";
const CHOSEN = "A:\\docs\\contract.edited.pdf";
const WORK = "C:\\Users\\me\\AppData\\Roaming\\PdfEditor\\PdfEditor\\data\\work\\edited-1.pdf";
const OK_WRITE = { status: "ok" as const };

function openDocument() {
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 3, dirty: true });
}

function doc() {
  return useDocuments.getState().documents.get(DOC);
}

describe("commitToolOutput", () => {
  beforeEach(() => {
    resetFakeBridge();
    vi.clearAllMocks();
    useAppStore.setState({ defaultSaveFolder: null });
    openDocument();
    commandFakes.workFilePath.mockResolvedValue({ status: "ok", data: WORK });
    commandFakes.deleteWorkFiles.mockResolvedValue({ status: "ok", data: null });
    commandFakes.saveDocument.mockResolvedValue({ status: "ok", data: null });
  });

  it("commit_writes_work_file_then_saves_target", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
    const write = vi.fn(async () => OK_WRITE);

    const result = await commitToolOutput(DOC, DOC, ".edited", write);

    expect(result).toEqual({ outcome: "saved" });
    expect(fakeBridge.pickSavePath).toHaveBeenCalledWith(
      expect.objectContaining({ defaultPath: "A:\\docs\\contract.edited.pdf" }),
    );
    expect(commandFakes.workFilePath).toHaveBeenCalledWith("edited");
    expect(write).toHaveBeenCalledWith(WORK, expect.anything());
    expect(commandFakes.saveDocument).toHaveBeenCalledWith(WORK, CHOSEN, null);
    expect(commandFakes.deleteWorkFiles).toHaveBeenCalledWith([WORK]);
    expect(doc()?.savedPath).toBe(CHOSEN);
    expect(doc()?.dirty).toBe(false);
  });

  // Review focus 4: the result goes over the open file itself.
  it("commit_over_open_file_reloads_tab", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(DOC);
    expect(doc()?.savedRevision ?? 0).toBe(0);

    await commitToolOutput(DOC, DOC, ".organized", async () => OK_WRITE);

    expect(commandFakes.saveDocument).toHaveBeenCalledWith(WORK, DOC, null);
    expect(doc()?.savedPath).toBe(DOC);
    expect(doc()?.savedRevision).toBe(1);
  });

  it("commit_cancelled_writes_nothing", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(null);
    const write = vi.fn(async () => OK_WRITE);

    const result = await commitToolOutput(DOC, DOC, ".ocr-edited", write);

    expect(result).toEqual({ outcome: "cancelled" });
    expect(commandFakes.workFilePath).not.toHaveBeenCalled();
    expect(write).not.toHaveBeenCalled();
    expect(commandFakes.saveDocument).not.toHaveBeenCalled();
    expect(doc()?.savedPath).toBeUndefined();
  });

  it("commit_failed_write_deletes_work_file_and_returns_error", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
    const error = { key: "encoding_mismatch", data: { detail: "no glyph for ř" } };

    const result = await commitToolOutput(DOC, DOC, ".edited", async () => ({
      status: "error",
      error,
    }));

    expect(result).toEqual({ outcome: "failed", error });
    expect(commandFakes.saveDocument).not.toHaveBeenCalled();
    expect(commandFakes.deleteWorkFiles).toHaveBeenCalledWith([WORK]);
    expect(doc()?.savedPath).toBeUndefined();
    expect(doc()?.dirty).toBe(true);
  });

  // Review focus 1, front-end half: Rust refuses the rename because the
  // target is open elsewhere; the tab keeps its file.
  it("commit_failed_save_keeps_the_tab_and_returns_error", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
    const error = { key: "io_error", data: { detail: "file_locked" } };
    commandFakes.saveDocument.mockResolvedValue({ status: "error", error });

    const result = await commitToolOutput(DOC, DOC, ".edited", async () => OK_WRITE);

    expect(result).toEqual({ outcome: "failed", error });
    expect(commandFakes.deleteWorkFiles).toHaveBeenCalledWith([WORK]);
    expect(doc()?.savedPath).toBeUndefined();
    expect(doc()?.savedRevision ?? 0).toBe(0);
  });

  // Fix round 1, finding 5: the save is done; only the work file stays.
  it("commit_with_a_refused_cleanup_stays_saved_and_names_the_cleanup_failure", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(CHOSEN);
    const locked = { key: "io_error", data: { detail: "file_locked" } };
    commandFakes.deleteWorkFiles.mockResolvedValue({ status: "error", error: locked });

    const result = await commitToolOutput(DOC, DOC, ".edited", async () => OK_WRITE);

    expect(result).toEqual({ outcome: "saved", cleanupError: locked });
    expect(doc()?.savedPath).toBe(CHOSEN);
  });

  // Fix round 2, finding 1. Behaviour: the replace is done, so the tool's
  // save is done, whatever the cleanup of the work file does. Input: the
  // result goes over the open file; the cleanup call rejects, or returns a
  // refusal. Expected (the brief of fix round 2): outcome saved, the revision
  // moves once, the tab is not dirty, the cleanup failure is a separate
  // `cleanupError`, and the tool wrote once.
  it.each([
    [
      "rejects",
      () => commandFakes.deleteWorkFiles.mockRejectedValue(new Error("ipc closed")),
      { key: "internal", data: { detail: "ipc closed" } },
    ],
    [
      "returns a refusal",
      () =>
        commandFakes.deleteWorkFiles.mockResolvedValue({
          status: "error",
          error: { key: "io_error", data: { detail: "file_locked" } },
        }),
      { key: "io_error", data: { detail: "file_locked" } },
    ],
  ])("commit_with_a_cleanup_that_%s_stays_saved_once", async (_kind, failCleanup, cleanupError) => {
    fakeBridge.pickSavePath.mockResolvedValue(DOC);
    failCleanup();
    const write = vi.fn(async () => OK_WRITE);

    const result = await commitToolOutput(DOC, DOC, ".organized", write);

    expect(result).toEqual({ outcome: "saved", cleanupError });
    expect(doc()?.savedPath).toBe(DOC);
    expect(doc()?.savedRevision).toBe(1);
    expect(doc()?.dirty).toBe(false);
    expect(write).toHaveBeenCalledTimes(1);
    expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1);
  });

  // Finding 1: a retry must not repeat a change that is on disk. Expected:
  // the toolbar Save after such a commit finds nothing to write, so the
  // replace ran once in total and the revision stays at 1.
  it("a_toolbar_save_after_a_commit_with_a_rejected_cleanup_writes_nothing", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(DOC);
    commandFakes.deleteWorkFiles.mockRejectedValue(new Error("ipc closed"));
    await commitToolOutput(DOC, DOC, ".organized", async () => OK_WRITE);

    const second = await saveDocument(DOC);

    expect(second).toEqual({ outcome: "saved" });
    expect(commandFakes.saveDocument).toHaveBeenCalledTimes(1);
    expect(doc()?.savedRevision).toBe(1);
  });

  it("commit_uses_the_default_save_folder_for_the_suggested_path", async () => {
    useAppStore.setState({ defaultSaveFolder: "D:\\out" });
    fakeBridge.pickSavePath.mockResolvedValue(null);

    await commitToolOutput(DOC, DOC, ".organized", async () => OK_WRITE);

    expect(fakeBridge.pickSavePath).toHaveBeenCalledWith(
      expect.objectContaining({ defaultPath: "D:\\out\\contract.organized.pdf" }),
    );
  });
});

describe("saveErrorMessageKey", () => {
  it("names the message of each atomic-save detail key", () => {
    expect(saveErrorMessageKey({ key: "io_error", data: { detail: "file_locked" } })).toBe(
      "errors:file_locked",
    );
    expect(saveErrorMessageKey({ key: "io_error", data: { detail: "disk_full" } })).toBe(
      "errors:disk_full",
    );
    expect(saveErrorMessageKey({ key: "io_error", data: { detail: "access_denied" } })).toBe(
      "errors:access_denied",
    );
  });

  it("gives null for any other error", () => {
    expect(saveErrorMessageKey({ key: "io_error", data: { detail: "cable pulled" } })).toBeNull();
    expect(saveErrorMessageKey({ key: "encoding_mismatch", data: { detail: "file_locked" } })).toBeNull();
    expect(saveErrorMessageKey({ key: "io_error", data: null })).toBeNull();
  });
});

// Fix round 1, finding 6: the toolbar, the shortcuts and the close guard
// tell the user why a save failed.
describe("toastSaveFailure", () => {
  beforeEach(() => toastFake.mockClear());

  it("shows the translated cause of a failed save", () => {
    const locked = { key: "io_error", data: { detail: "file_locked" } };

    toastSaveFailure({ outcome: "failed", error: locked }, DOC);

    expect(toastFake).toHaveBeenCalledWith({
      variant: "destructive",
      title: i18n.t("workspace:save_toast.failed"),
      description: i18n.t("errors:file_locked"),
    });
  });

  it("shows the error's own message when it is not an atomic-save cause", () => {
    toastSaveFailure({ outcome: "failed", error: { key: "internal", data: { detail: "boom" } } }, DOC);

    expect(toastFake).toHaveBeenCalledWith(
      expect.objectContaining({ description: i18n.t("errors:internal", { detail: "boom" }) }),
    );
  });

  it("shows nothing for a save that did not fail", () => {
    toastSaveFailure({ outcome: "saved" }, DOC);
    toastSaveFailure({ outcome: "cancelled" }, DOC);

    expect(toastFake).not.toHaveBeenCalled();
  });
});
