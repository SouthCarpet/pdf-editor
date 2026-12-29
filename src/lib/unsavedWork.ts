// Plan 050 task D2-UX-2 (R1): one place that answers "does this document
// have work that would be lost silently right now?".
//
// Three sources feed it today:
//   - the pending annotations of the Forms or Annotations sub-tool and the
//     typed AcroForm values, unless the last timed save holds them as they
//     are now (`hasPendingWork`, the shared rule of `@/lib/saveSnapshot`).
//   - any other unsaved edit the stores already track, via
//     `documentStore`'s per-document `dirty` flag. `EditTextPanel` wires an
//     in-progress (not yet Applied) text-run edit into it - the "unsaved
//     OCR text edit" case named in the task brief, since Edit > Text is
//     where a document's recognised text gets rewritten.
//   - the page changes of Organize that wait for "Apply changes".
//
// Kept as plain functions reading store snapshots (not only hooks) because
// the window-close listener and the tab-close guard both need the answer
// from an event handler, outside any render.
import { useDocuments, type DocId } from "@/stores/documentStore";
import { hasPendingWork, timedSaveOf, useHasPendingWork } from "@/lib/saveSnapshot";
import { isStaged, useOrganizeStore } from "@/stores/organizeStore";

function hasOtherTrackedEdit(docId: DocId): boolean {
  return (
    useDocuments.getState().documents.get(docId)?.dirty === true ||
    isStaged(useOrganizeStore.getState().byDoc[docId])
  );
}

/** Imperative check for use outside React (event handlers, the window
 * close listener). */
export function hasUnsavedWork(docId: DocId): boolean {
  return hasPendingWork(docId) || hasOtherTrackedEdit(docId);
}

/** Reactive version for components that must re-render when the answer
 * changes (the tab's unsaved-changes dot). */
export function useHasUnsavedWork(docId: DocId): boolean {
  const pending = useHasPendingWork(docId);
  const other = useDocuments((s) => s.documents.get(docId)?.dirty === true);
  const staged = useOrganizeStore((s) => isStaged(s.byDoc[docId]));
  return pending || other || staged;
}

/** After a timed save nothing is unsaved, but "Save as" still has work: it
 * writes the pending items into another file. */
export function canSaveAs(docId: DocId): boolean {
  return hasUnsavedWork(docId) || timedSaveOf(docId) !== undefined;
}

export function useCanSaveAs(docId: DocId): boolean {
  const unsaved = useHasUnsavedWork(docId);
  const timed = useDocuments((s) => s.documents.get(docId)?.timedSave !== undefined);
  return unsaved || timed;
}

/** Every open document id that currently has unsaved work, in the order
 * `documentStore` holds them. Used to decide whether the window close
 * guard needs to appear, and which documents it should list. */
export function unsavedDocIds(): DocId[] {
  const { documents } = useDocuments.getState();
  return Array.from(documents.keys()).filter((id) => hasUnsavedWork(id));
}
