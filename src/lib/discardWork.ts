import { deleteRecoveryRecord } from "@/lib/recoveryRecord";
import { useDocuments, type DocId } from "@/stores/documentStore";
import { clearPendingWork } from "@/stores/pendingWork";

/** The user gives up the unsaved work of a document. It writes nothing: the
 * file keeps what the last timed save put into it. */
export async function discardWork(docId: DocId): Promise<void> {
  clearPendingWork(docId);
  useDocuments.getState().dropTimedSave(docId);
  useDocuments.getState().markDirty(docId, false);
  // Plan 062 T4.3 R3: drop the autosave row so the next open does not
  // re-offer work the user just discarded ("Neukladať"). Await the
  // delete before the document closes; a fire-and-forget would lose the
  // IPC on window teardown. After the stores: their change can write the row
  // one more time.
  await deleteRecoveryRecord(docId);
}
