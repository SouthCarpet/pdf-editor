// Plan 177 A6, controller call 33: a tool, a Pipeline or another program
// replaces the file of an open tab.
//
// The stamp of the file (`savedStamp`) says whether the file is still the one
// that the tab knows. It is compared when the tab comes to the screen, when
// the window gets the focus, when a job ends, and before each save.
//
// - With no unsaved work the tab reads the file again.
// - With unsaved work the tab keeps its content until the user decides. That
//   work belongs to the older version: a place, a field number and a page
//   number mean something else in a newer file. So the app copies the file when
//   the first unsaved change comes (`olderVersions`), and this copy becomes the
//   base copy of the tab, as after a timed save. Each read and each save of the
//   tab then starts from it.
import { commands, type BaseCopy } from "@/bindings";
import { fileOnDisk, workingSource } from "@/lib/documentFiles";
import { sameStamp, stampOf } from "@/lib/fileStamp";
import { deleteRecoveryRecord, syncRecoveryRecord } from "@/lib/recoveryRecord";
import { isSaveQueueFree, runInSaveQueue } from "@/lib/saveQueue";
import { hasUnsavedWork } from "@/lib/unsavedWork";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments, type DocId, type OpenDocument } from "@/stores/documentStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { useOrganizeStore } from "@/stores/organizeStore";
import { clearPendingWork } from "@/stores/pendingWork";

function documentOf(docId: DocId): OpenDocument | undefined {
  return useDocuments.getState().documents.get(docId);
}

/**
 * Compares the file of the tab with the one that the tab knows. The caller
 * holds the save queue of `docId`: during a save the file is newer than the
 * store for a moment, and that is no news.
 */
export async function lookAtFile(docId: DocId): Promise<void> {
  const known = documentOf(docId)?.savedStamp;
  if (!known) return;
  const stamp = await stampOf(fileOnDisk(docId));
  if (!sameStamp(documentOf(docId)?.savedStamp, known)) return;
  const { setFileNews, showNewerFile } = useDocuments.getState();
  if (sameStamp(stamp, known)) return setFileNews(docId, undefined);
  if (stamp !== null && !hasUnsavedWork(docId)) {
    // What a timed save wrote was in the file, and the newer file took its
    // place. A tool started from that file, so the items are in it.
    clearPendingWork(docId);
    void deleteRecoveryRecord(docId);
    return showNewerFile(docId, stamp);
  }
  await showOlderVersion(docId);
  setFileNews(docId, stamp === null ? "gone" : "changed");
}

/** Call it when something can have replaced the file. */
export function checkFile(docId: DocId): Promise<void> {
  return runInSaveQueue(docId, () => lookAtFile(docId));
}

/** The file that the tab shows, for its viewer. A run of OCR can hold the
 * queue for minutes, and then the page comes first. */
export async function fileToShow(docId: DocId): Promise<string> {
  if (isSaveQueueFree(docId)) await checkFile(docId);
  return workingSource(docId);
}

/** True when a save to `path` would replace a file that is newer than the
 * tab. The path of the user can have other capitals. */
export async function isNewerFile(path: string, docId: DocId | undefined): Promise<boolean> {
  const known = docId === undefined ? undefined : documentOf(docId)?.savedStamp;
  if (docId === undefined || !known) return false;
  if (fileOnDisk(docId).toLowerCase() !== path.toLowerCase()) return false;
  const stamp = await stampOf(path);
  return stamp !== null && !sameStamp(stamp, known);
}

interface OlderVersion {
  revision: number | undefined;
  copy: Promise<BaseCopy | null>;
}

/** The copy of each file that has unsaved work, from before that work. */
const olderVersions = new Map<DocId, OlderVersion>();

/** The tab starts from its older version now. Nothing to do when a timed save
 * made it start from a copy already. */
async function showOlderVersion(docId: DocId): Promise<void> {
  const kept = olderVersions.get(docId);
  if (kept === undefined || kept.revision !== documentOf(docId)?.savedRevision) return;
  const copy = await kept.copy;
  const doc = documentOf(docId);
  if (copy === null || doc === undefined || doc.timedSave !== undefined) return;
  if (olderVersions.get(docId) !== kept) return;
  olderVersions.delete(docId);
  useDocuments.getState().startTimedSave(docId, copy);
  await syncRecoveryRecord(docId);
}

/** Copies the files of the documents that have unsaved work, and deletes a
 * copy after the next save and when the tab closes. The result stops it. */
export function startOlderVersions(): () => void {
  let isWaiting = false;
  // A save changes the stores one after another, so the look comes after them.
  const look = () => {
    if (isWaiting) return;
    isWaiting = true;
    queueMicrotask(() => {
      isWaiting = false;
      keepOlderVersions();
    });
  };
  const stops = [
    useAnnotations.subscribe(look),
    useFormDrafts.subscribe(look),
    useOrganizeStore.subscribe(look),
    useDocuments.subscribe(look),
  ];
  return () => {
    stops.forEach((stop) => stop());
    for (const kept of olderVersions.values()) void deleteOlderVersion(kept);
    olderVersions.clear();
  };
}

function keepOlderVersions(): void {
  const { documents } = useDocuments.getState();
  for (const [docId, kept] of olderVersions) {
    const doc = documents.get(docId);
    if (doc !== undefined && doc.savedRevision === kept.revision && !doc.timedSave) continue;
    olderVersions.delete(docId);
    void deleteOlderVersion(kept);
  }
  for (const doc of documents.values()) {
    if (doc.timedSave || !doc.savedStamp || olderVersions.has(doc.id)) continue;
    if (!hasUnsavedWork(doc.id)) continue;
    olderVersions.set(doc.id, { revision: doc.savedRevision, copy: copyOf(doc) });
  }
}

/** Null when there is no copy of the version that the tab shows: the disk is
 * full, or the file is newer already. */
async function copyOf(doc: OpenDocument): Promise<BaseCopy | null> {
  try {
    const made = await commands.makeBaseCopy(fileOnDisk(doc.id));
    if (made.status === "error") return null;
    if (sameStamp(made.data.source_stamp, doc.savedStamp)) return made.data;
    await commands.deleteBaseCopy(made.data.path);
  } catch (reason) {
    console.warn("[file] no copy of the file before the changes", reason);
  }
  return null;
}

/** A copy that stays goes at the next start: no record names it. */
async function deleteOlderVersion({ copy }: OlderVersion): Promise<void> {
  const made = await copy;
  if (made !== null) await commands.deleteBaseCopy(made.path).catch(() => undefined);
}
