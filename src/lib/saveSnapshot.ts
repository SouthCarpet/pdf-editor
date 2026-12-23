// Plan 177 A3 P4: the pending work of a document, and the one rule that
// says whether it is unsaved. The close question, the mark of the tab, the
// recovery record and the first check of a save all use this rule.
//
// Without a timed save, each pending item and each typed value is unsaved.
// After a timed save they stay pending, so they are unsaved only when they
// differ from what that save wrote. An empty list can differ too: the user
// took the only item back, and the file still holds it.
import { NO_ANNOTATIONS, useAnnotations, type ClientAnnotation } from "@/stores/annotationsStore";
import {
  useDocuments,
  type DocId,
  type SaveSnapshot,
  type TimedSave,
} from "@/stores/documentStore";
import {
  isDraftDirty,
  NO_FORM_DRAFT,
  useFormDrafts,
  type FormDraft,
  type FormValues,
} from "@/stores/formDraftStore";

export function timedSaveOf(docId: DocId): TimedSave | undefined {
  return useDocuments.getState().documents.get(docId)?.timedSave;
}

function itemsOf(docId: DocId): readonly ClientAnnotation[] {
  return useAnnotations.getState().byDoc[docId] ?? NO_ANNOTATIONS;
}

/** Every typed value, or null when a save wrote them all. */
function unsavedValues(draft: FormDraft | undefined): FormValues | null {
  const { values } = draft ?? NO_FORM_DRAFT;
  return draft !== undefined && isDraftDirty(draft) ? values : null;
}

export function takeSnapshot(docId: DocId): SaveSnapshot {
  return {
    annotations: itemsOf(docId),
    formValues: unsavedValues(useFormDrafts.getState().byDoc[docId]),
  };
}

/** The stores never change an item in place, so the same object is the same
 * state of the item, also after an undo and a redo. */
function sameItems(
  one: readonly ClientAnnotation[],
  other: readonly ClientAnnotation[],
): boolean {
  return one.length === other.length && one.every((item, index) => item === other[index]);
}

function sameValues(one: FormValues | null, other: FormValues | null): boolean {
  if (one === null || other === null) return one === other;
  const ids = Object.keys(one);
  return (
    ids.length === Object.keys(other).length &&
    ids.every((id) => id in other && one[id] === other[id])
  );
}

function hasUnsavedItems(
  items: readonly ClientAnnotation[],
  timedSave: TimedSave | undefined,
): boolean {
  if (timedSave === undefined) return items.length > 0;
  return timedSave.written === null || !sameItems(items, timedSave.written.annotations);
}

function hasUnsavedValues(
  draft: FormDraft | undefined,
  timedSave: TimedSave | undefined,
): boolean {
  const values = unsavedValues(draft);
  if (timedSave === undefined) return values !== null;
  return timedSave.written === null || !sameValues(values, timedSave.written.formValues);
}

/** True when a pending item or a typed value is not in the user's file. */
export function hasPendingWork(docId: DocId): boolean {
  const timedSave = timedSaveOf(docId);
  return (
    hasUnsavedItems(itemsOf(docId), timedSave) ||
    hasUnsavedValues(useFormDrafts.getState().byDoc[docId], timedSave)
  );
}

/** `hasPendingWork` for a component that shows the answer. */
export function useHasPendingWork(docId: DocId): boolean {
  const timedSave = useDocuments((s) => s.documents.get(docId)?.timedSave);
  const items = useAnnotations((s) => hasUnsavedItems(s.byDoc[docId] ?? NO_ANNOTATIONS, timedSave));
  const values = useFormDrafts((s) => hasUnsavedValues(s.byDoc[docId], timedSave));
  return items || values;
}
