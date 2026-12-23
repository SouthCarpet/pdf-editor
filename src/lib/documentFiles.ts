// Plan 177 A3 P4: the two files of an open document. A caller chooses one of
// them on purpose; there is no third function that hides the choice.
import { useDocuments, type DocId } from "@/stores/documentStore";

/**
 * The file that the app reads to show, to edit, to print and to run a tool.
 * Plan 119 p1: it holds every value saved so far, so a second save keeps the
 * values of the first one instead of starting from the original again.
 * Read it when the work starts, not at render: a save can change it.
 */
export function workingSource(docId: DocId): string {
  return fileOnDisk(docId);
}

/** The user's file: for Compare, "Show in folder", Convert and every text
 * with a file name. */
export function fileOnDisk(docId: DocId): string {
  return useDocuments.getState().documents.get(docId)?.savedPath ?? docId;
}
