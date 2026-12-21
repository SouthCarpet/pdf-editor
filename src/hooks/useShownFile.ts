// Plan 177 A1, fix round 1, finding 4: the file that the open tab shows.
// After a save the tab shows the saved file (`savedPath`); a save over the
// shown file keeps its path and writes new bytes, so `revision` changes. A
// panel that reads the open document keys its load on both.
import { pathKey } from "@/lib/fileOpening";
import { useDocuments, type OpenDocument } from "@/stores/documentStore";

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

/**
 * Plan 177 A1, fix round 2, finding 2: the saved revision of a file that a
 * view shows by its path and not as one open tab (the two panes of
 * Compare). It counts the saves of every open tab that shows this file. A
 * save to the file adds one to the count of its tab, so the number changes
 * each time a save writes new bytes to the path.
 */
export function useFileRevision(file: string | null): number {
  return useDocuments((s) => fileRevision(s.documents.values(), file));
}

function fileRevision(documents: Iterable<OpenDocument>, file: string | null): number {
  if (file === null) return 0;
  const key = pathKey(file);
  let revision = 0;
  for (const document of documents) {
    if (pathKey(document.savedPath ?? document.path) === key) {
      revision += document.savedRevision ?? 0;
    }
  }
  return revision;
}
