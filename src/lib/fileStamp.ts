// Plan 177 A3 P4: the stamp (size and last write time) of a file says
// whether the file is still the one that the app wrote.
import { commands, type FileStamp } from "@/bindings";

/** Null when the file is gone or cannot be read. */
export async function stampOf(path: string): Promise<FileStamp | null> {
  try {
    const result = await commands.fileStamp(path);
    return result.status === "ok" ? result.data : null;
  } catch {
    return null;
  }
}

/** False when one of the two is not known. */
export function sameStamp(
  one: FileStamp | null | undefined,
  other: FileStamp | null | undefined,
): boolean {
  return (
    one != null &&
    other != null &&
    one.size_bytes === other.size_bytes &&
    one.modified_ms === other.modified_ms
  );
}
