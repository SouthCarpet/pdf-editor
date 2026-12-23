// Plan 177 A1, fix round 1, finding 4: the content that the open tab shows.
// After a save the tab shows the saved file (`savedPath`); a save over the
// shown file keeps its path and writes new bytes, so `revision` changes. A
// panel that reads the open document keys its load on both.
//
// Plan 177 A3 P4: `source` names the content and is not the file to read. An
// effect or an action reads `workingSource(docPath)` when it starts.
import { useDocuments } from "@/stores/documentStore";

export interface ShownFile {
  /** Names the content: the last saved copy, or `docPath` before a save. */
  source: string;
  /** The saved revision; it changes at each save that the tab shows. */
  revision: number;
}

export function useShownFile(docPath: string): ShownFile {
  const source = useDocuments((s) => s.documents.get(docPath)?.savedPath ?? docPath);
  const revision = useDocuments((s) => s.documents.get(docPath)?.savedRevision ?? 0);
  return { source, revision };
}
