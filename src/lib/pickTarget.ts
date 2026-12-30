// Plan 177 A5, controller calls 23 and 27: which file a save may replace. A
// file with a signature stays as it is, so the user picks another name before
// a tool starts its work. A6, call 33: a file that is newer than the tab is
// replaced only when the user says so.
//
// The rule is in Rust (`is_kept`), and every write of the app asks it again
// right before it replaces the file. This check only comes earlier.
import { commands, type FileStamp } from "@/bindings";
import { pickSavePath, type PickSavePathOptions } from "@/tauri/bridge";
import { sameStamp, stampOf } from "@/lib/fileStamp";
import { isNewerFile } from "@/lib/fileNews";
import { useDocuments, type DocId } from "@/stores/documentStore";
import { useSignedTarget, type SignedTargetAnswer } from "@/stores/signedTargetStore";

/** The save dialog of the app. `docId` is the document that the save belongs
 * to; a Home tool has none. Null when the user cancels. */
export async function pickTarget(
  options: PickSavePathOptions,
  docId?: DocId,
): Promise<string | null> {
  for (;;) {
    const path = await pickSavePath(options);
    const answer = path === null ? "cancel" : await mayReplace(path, docId);
    if (answer !== "other-name") return answer === "cancel" ? null : path;
  }
}

/** Asks the user when the file at `path` should stay. "replace" with no
 * question for each other file. */
export async function mayReplace(path: string, docId?: DocId): Promise<SignedTargetAnswer> {
  if (await isKept(path, docId)) return useSignedTarget.getState().ask(path, "signed");
  if (await isNewerFile(path, docId)) return useSignedTarget.getState().ask(path, "newer");
  return "replace";
}

/** True when no save may replace the file at `path`. A check with no answer
 * stops nobody: the write asks again and names the cause. */
export async function isKept(path: string, docId?: DocId): Promise<boolean> {
  try {
    const kept = await commands.signedFileIsKept(path, await ownStamp(path, docId));
    return kept.status === "ok" && kept.data;
  } catch {
    return false;
  }
}

/** Says why the file at `path` stays. False when the user cancels. */
export async function wantsOtherName(path: string): Promise<boolean> {
  return (await useSignedTarget.getState().ask(path, "signed")) === "other-name";
}

/** The stamp of the last save of the document, when `path` is still the file
 * that this save wrote. It lets the next save replace that file, also when
 * the edits broke a signature in it. */
export async function ownStamp(path: string, docId?: DocId): Promise<FileStamp | null> {
  const doc = docId === undefined ? undefined : useDocuments.getState().documents.get(docId);
  if (doc?.savedPath?.toLowerCase() !== path.toLowerCase()) return null;
  const stamp = doc?.savedStamp ?? null;
  return sameStamp(await stampOf(path), stamp) ? stamp : null;
}
