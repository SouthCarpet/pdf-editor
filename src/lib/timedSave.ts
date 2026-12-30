// Plan 177 A3 P4: one timed save of one document. It runs in the save queue
// (`fileAutosave.ts` calls it on a timer).
//
// It writes the base copy, the pending items and the typed form values into
// the user's file, and changes no item, no typed value and no undo step.
// Without the base copy the next save would start from a file that already
// holds the items, and would write each one a second time.
import { commands, type BaseCopy } from "@/bindings";
import {
  useDocuments,
  type DocId,
  type OpenDocument,
  type TimedWork,
} from "@/stores/documentStore";
import { lookAtFile } from "@/lib/fileNews";
import { sameStamp, stampOf } from "@/lib/fileStamp";
import { syncRecoveryRecord, writeRecoveryRecord } from "@/lib/recoveryRecord";
import { hasPendingWork, takeSnapshot, timedSaveOf } from "@/lib/saveSnapshot";
import { checkedSource, withWorkFiles, writeSteps } from "@/lib/saveSteps";
import type { CommandError, WorkFiles } from "@/lib/workFiles";

/**
 * - "skipped": there was nothing to write, or the document closed or its
 *   work was discarded before the file was replaced.
 * - "signed": the file holds a right signature, and a save would break it.
 */
export type TimedSaveResult = { cleanupError?: CommandError } & (
  | { outcome: "saved" | "skipped" | "signed" }
  | { outcome: "failed"; error: CommandError }
);

/** A document that a timed save can write: it has a saved file. */
type SavedDocument = OpenDocument & { savedPath: string };

const TARGET_CHANGED: CommandError = { key: "io_error", data: { detail: "target_changed" } };

function failed(error: CommandError): TimedSaveResult {
  return { outcome: "failed", error };
}

/** The caller holds the save queue of `docId`. */
export async function timedSaveNow(docId: DocId): Promise<TimedSaveResult> {
  const doc = useDocuments.getState().documents.get(docId);
  if (!hasSavedFile(doc) || !hasPendingWork(docId)) return { outcome: "skipped" };
  try {
    // A newer file stays: the stamps differ then, and the save stops.
    await lookAtFile(docId);
    return await withWorkFiles((work) => writeSavedFile(doc, work));
  } catch (reason) {
    const detail = reason instanceof Error ? reason.message : String(reason);
    return failed({ key: "internal", data: { detail } });
  }
}

function hasSavedFile(doc: OpenDocument | undefined): doc is SavedDocument {
  return doc?.savedPath !== undefined;
}

async function writeSavedFile(doc: SavedDocument, work: WorkFiles): Promise<TimedSaveResult> {
  if (!sameStamp(await stampOf(doc.savedPath), doc.savedStamp)) return failed(TARGET_CHANGED);
  const stopped = doc.timedSave === undefined ? await startBaseCopy(doc) : null;
  if (stopped) return stopped;
  const source = await checkedSource(doc.id);
  if (!source.ok) return failed(source.error);

  // Before the write: a change that comes while the file writes is not in it.
  const snapshot = takeSnapshot(doc.id);
  const staged = await writeSteps(source.value, snapshot, work);
  if (!staged.ok) return failed(staged.error);
  const written = { ...snapshot, refs: staged.value.annotations ?? [] };
  return replaceSavedFile(doc, source.value, staged.value.file ?? source.value, written);
}

/** Puts `file` in place of the user's file. A document that closed, or whose
 * work the user discarded, has no base copy `basePath` any more. */
async function replaceSavedFile(
  { id, savedPath, savedStamp }: SavedDocument,
  basePath: string,
  file: string,
  written: TimedWork,
): Promise<TimedSaveResult> {
  const isWanted = () => timedSaveOf(id)?.basePath === basePath;
  if (!isWanted()) return { outcome: "skipped" };
  // A crash after the replace must find a record that names the base copy.
  await writeRecoveryRecord(id);
  if (!isWanted()) {
    await syncRecoveryRecord(id);
    return { outcome: "skipped" };
  }
  const saved = await commands.saveDocument(file, savedPath, savedStamp ?? null);
  if (saved.status === "error") return failed(saved.error);
  const result = { basePath, written, savedAt: Date.now(), stamp: saved.data };
  useDocuments.getState().finishTimedSave(id, result);
  await syncRecoveryRecord(id);
  return { outcome: "saved" };
}

/** Makes the base copy of the first timed save. A result stops the save. */
async function startBaseCopy(doc: SavedDocument): Promise<TimedSaveResult | null> {
  const made = await commands.makeBaseCopy(doc.savedPath);
  if (made.status === "error") return failed(made.error);
  const stopped = await checkBaseCopy(doc, made.data);
  if (stopped) await deleteUnnamedCopy(made.data.path);
  else useDocuments.getState().startTimedSave(doc.id, made.data);
  return stopped;
}

/** The signature check reads the copy, so it checks the exact bytes that the
 * later saves start from. The copy has the bytes of the last save, so a
 * signature that this save broke stops nothing. */
async function checkBaseCopy(
  doc: SavedDocument,
  copy: BaseCopy,
): Promise<TimedSaveResult | null> {
  if (!sameStamp(copy.source_stamp, doc.savedStamp)) return failed(TARGET_CHANGED);
  const signed = await commands.signedFileIsKept(copy.path, copy.stamp);
  if (signed.status === "error") return failed(signed.error);
  if (signed.data) return { outcome: "signed" };
  const now = useDocuments.getState().documents.get(doc.id);
  const isSame = now?.savedRevision === doc.savedRevision && hasPendingWork(doc.id);
  return isSame ? null : { outcome: "skipped" };
}

/** No record names this copy yet, so a copy that stays goes at the next start. */
async function deleteUnnamedCopy(path: string): Promise<void> {
  const deleted = await commands.deleteBaseCopy(path);
  if (deleted.status === "error") {
    console.warn("[save] the base copy stays until the next start", deleted.error);
  }
}
