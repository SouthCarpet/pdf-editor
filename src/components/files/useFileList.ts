import { useEffect, useState } from "react";
import { fileOnDisk } from "@/lib/documentFiles";
import { moveItem, pathKey } from "@/lib/fileOpening";
import { useDocuments, type DocId, type OpenDocument } from "@/stores/documentStore";

/** A file in the list of a tool. The id belongs to the row: two rows can hold
 * the same file. */
export interface ListedFile {
  id: string;
  path: string;
  /** The open document whose file on the disk this is. */
  docId?: DocId;
  /** Another value says that the file must be read again. */
  version: string;
}

function versionOf(path: string, doc: OpenDocument | undefined): string {
  return [path, doc?.savedRevision, doc?.savedStamp?.modified_ms].join("|");
}

function listed(path: string): ListedFile {
  const documents = Array.from(useDocuments.getState().documents.values());
  const doc = documents.find(({ id }) => pathKey(fileOnDisk(id)) === pathKey(path));
  const shown = doc ? fileOnDisk(doc.id) : path;
  return { id: crypto.randomUUID(), path: shown, docId: doc?.id, version: versionOf(shown, doc) };
}

/** A save can give a document another file. The file of a closed one stays. */
function afterSave(file: ListedFile): ListedFile {
  const doc = file.docId && useDocuments.getState().documents.get(file.docId);
  if (!doc) return file;
  const path = fileOnDisk(doc.id);
  const version = versionOf(path, doc);
  return version === file.version ? file : { ...file, path, version };
}

/** Plan 177 A6, controller call 16: a file tool starts with the user's file of
 * the document that he looked at last, from Home too. */
export function openFile(): string[] {
  const { activeDocId } = useDocuments.getState();
  return activeDocId === null ? [] : [fileOnDisk(activeDocId)];
}

/** The list of a tool that takes many files. The rows on the screen and the
 * paths for Rust come from this one list, so their order is the same. */
export function useFileList(first: () => readonly string[]) {
  const [files, setFiles] = useState<ListedFile[]>(() => first().map(listed));

  useEffect(
    () =>
      useDocuments.subscribe(() =>
        setFiles((list) => {
          const next = list.map(afterSave);
          return next.some((file, row) => file !== list[row]) ? next : list;
        }),
      ),
    [],
  );

  return {
    files,
    paths: files.map((file) => file.path),
    add: (paths: readonly string[]) =>
      setFiles((list) => [...list, ...paths.map(listed)]),
    replace: (paths: readonly string[]) => setFiles(paths.map(listed)),
    remove: (id: string) => setFiles((list) => list.filter((file) => file.id !== id)),
    move: (id: string, to: number) =>
      setFiles((list) => moveItem(list, list.findIndex((file) => file.id === id), to)),
  };
}

/** The same for a tool that takes one file. The next file takes its place. */
export function useToolFile(first: () => readonly string[] = openFile) {
  const { files, replace, remove } = useFileList(first);
  const file = files.length === 0 ? null : files[0];
  return { file, path: file?.path ?? null, version: file?.version ?? "", replace, remove };
}
