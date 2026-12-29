import { useState } from "react";
import { moveItem } from "@/lib/fileOpening";

/** A file in the list of a tool. The id belongs to the row: two rows can hold
 * the same file. */
export interface ListedFile {
  id: string;
  path: string;
}

const listed = (path: string): ListedFile => ({ id: crypto.randomUUID(), path });

/** The list of a tool that takes many files. The rows on the screen and the
 * paths for Rust come from this one list, so their order is the same. */
export function useFileList(first: readonly string[] = []) {
  const [files, setFiles] = useState<ListedFile[]>(() => first.map(listed));
  return {
    files,
    paths: files.map((file) => file.path),
    add: (paths: readonly string[]) =>
      setFiles((list) => [...list, ...paths.map(listed)]),
    remove: (id: string) => setFiles((list) => list.filter((file) => file.id !== id)),
    move: (id: string, to: number) =>
      setFiles((list) => moveItem(list, list.findIndex((file) => file.id === id), to)),
  };
}
