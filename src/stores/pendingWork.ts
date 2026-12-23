import { clearAnnotationFieldLinks } from "./annotationHistory";
import { useAnnotations } from "./annotationsStore";
import { useFilledFields } from "./filledFieldsStore";
import { useFormDrafts } from "./formDraftStore";
import { historyStore } from "./historyStore";

/** Forgets the pending items, the typed form values and the undo history of
 * a document: after a discard and when the document closes. */
export function clearPendingWork(docId: string): void {
  useAnnotations.getState().clear(docId);
  useFilledFields.getState().clear(docId);
  useFormDrafts.getState().clear(docId);
  // After the items: their removal adds an undo step.
  historyStore.getState().clear(docId);
  clearAnnotationFieldLinks(docId);
}
