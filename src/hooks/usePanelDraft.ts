// Plan 177 A3 P4: the timed save waits while an open tool panel holds work
// that it cannot write yet: marked OCR words, moved pages, a changed crop.
// Edit Text has its own mark, `dirty` in the document store.
import { useEffect } from "react";
import type { DocId } from "@/stores/documentStore";

/** The open panels with a draft, by document. */
const drafts = new Map<DocId, number>();

function count(docId: DocId, change: 1 | -1): void {
  drafts.set(docId, (drafts.get(docId) ?? 0) + change);
}

/** The draft counts only while the panel is open. */
export function usePanelDraft(docId: DocId, hasDraft: boolean): void {
  useEffect(() => {
    if (!hasDraft) return;
    count(docId, 1);
    return () => count(docId, -1);
  }, [docId, hasDraft]);
}

export function hasPanelDraft(docId: DocId): boolean {
  return (drafts.get(docId) ?? 0) > 0;
}
