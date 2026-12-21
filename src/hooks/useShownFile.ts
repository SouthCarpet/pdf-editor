// Plan 177 A1, fix round 1, finding 4: the file that the open tab shows.
// After a save the tab shows the saved file (`savedPath`); a save over the
// shown file keeps its path and writes new bytes, so `revision` changes. A
// panel that reads the open document keys its load on both.
import { useDocuments } from "@/stores/documentStore";

export interface ShownFile {
  /** The file to read: the last saved copy, or `docPath` before a save. */
  source: string;
  /** The saved revision; it changes at each save. */
  revision: number;
}

export function useShownFile(docPath: string): ShownFile {
  const source = useDocuments((s) => s.documents.get(docPath)?.savedPath ?? docPath);
  const revision = useDocuments((s) => s.documents.get(docPath)?.savedRevision ?? 0);
  return { source, revision };
}
