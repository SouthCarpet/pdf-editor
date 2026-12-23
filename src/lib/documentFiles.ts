// Plan 177 A3 P4: the two files of an open document. A caller chooses one of
// them on purpose; there is no third function that hides the choice.
import { useDocuments, type DocId } from "@/stores/documentStore";

/**
 * The file that the app reads to show, to edit, to print and to run a tool.
 * Plan 119 p1: it holds every value saved so far, so a second save keeps the
 * values of the first one instead of starting from the original again.
 * After a timed save it is the base copy: the user's file then also holds
 * the pending items, and the app draws those on top of the page.
 * Read it when the work starts, not at render: a save can change it.
 */
export function workingSource(docId: DocId): string {
  const { basePath } = useDocuments.getState().documents.get(docId)?.timedSave ?? {};
  return basePath ?? fileOnDisk(docId);
}

/** The user's file: for Compare, "Show in folder", Convert and every text
 * with a file name. */
export function fileOnDisk(docId: DocId): string {
  return useDocuments.getState().documents.get(docId)?.savedPath ?? docId;
}
