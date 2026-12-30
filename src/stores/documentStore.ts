import { create } from "zustand";
import type { AnnotationRef, BaseCopy, FileStamp } from "@/bindings";
import type { ClientAnnotation } from "./annotationsStore";
import type { FormValues } from "./formDraftStore";
import { clearPendingWork } from "./pendingWork";

export type DocId = string;

/** The unsaved work of a document at one moment. A save writes what its
 * snapshot holds; work added later stays unsaved. */
export interface SaveSnapshot {
  annotations: readonly ClientAnnotation[];
  /** The typed form values, or null when no value is unsaved. */
  formValues: FormValues | null;
}

/** What the last timed save put into the saved file, on top of the base copy. */
export interface TimedWork extends SaveSnapshot {
  /** The object of each written annotation in the saved file. */
  refs: readonly (AnnotationRef | null)[];
}

/**
 * Plan 177 A3 P4. A timed save writes the pending work into the saved file
 * and keeps it pending. The app then shows and edits the base copy: the
 * saved file as it was before the first timed save. The next manual save
 * starts from the base copy and drops it.
 */
export interface TimedSave {
  basePath: string;
  /** The stamp of the base copy. Another one says that it is damaged. */
  baseStamp: FileStamp;
  /** Null after a recovery: what the saved file holds is not known. */
  written: TimedWork | null;
  /** The time of the last timed save; null before the first one. */
  savedAt: number | null;
}

export interface OpenDocument {
  id: DocId;
  path: string;
  pageCount: number;
  dirty: boolean;
  /** Where the shared save flow (`@/lib/documentSave`) last wrote this
   * document's pending edits. `undefined` means "never saved to a chosen
   * path yet" - that is what makes global "Uložiť" behave like "Uložiť
   * ako" the first time (plan 060 task T1, R2). */
  savedPath?: string;
  /** The stamp of the user's file (`fileOnDisk`) when the tab last read or
   * wrote it. Another stamp on the disk says that something else changed the
   * file. Null or undefined: not known. */
  savedStamp?: FileStamp | null;
  /** The file on the disk is not the one that the tab shows, and the tab goes
   * on to show its own content (`src/lib/fileNews.ts`). */
  fileNews?: FileNews;
  /** Plan 119 p1: counts successful saves. A save to the same path keeps
   * `savedPath`, so the viewer reloads on this number, not on the path. A
   * timed save does not raise it, because the page on screen stays. */
  savedRevision?: number;
  timedSave?: TimedSave;
}

/** "changed": a tool or another program wrote a newer file. "gone": the file is
 * not in its place, or its disk is not there. */
export type FileNews = "changed" | "gone";

/** The result of a timed save. */
export interface FinishedTimedSave {
  basePath: string;
  written: TimedWork;
  savedAt: number;
  stamp: FileStamp | null;
}

/** What a recovery knows about the files of a document. */
export interface RecoveredFiles {
  saved?: { path: string; stamp: FileStamp };
  timedSave?: TimedSave;
}

interface DocState {
  documents: Map<DocId, OpenDocument>;
  activeDocId: DocId | null;
  /** Plan 177 A1: counts the saves of the whole app since its start, the
   * timed ones too, and each newer file that the app found in place of the
   * file of a tab. It never goes down, also when a tab closes, so Compare can
   * tell that a file changed after a comparison started. */
  saveCount: number;
  add: (doc: OpenDocument) => void;
  setActive: (id: DocId | null) => void;
  markDirty: (id: DocId, dirty: boolean) => void;
  /** After a manual save or a tool save. It ends the timed save: the tab
   * shows the saved file, which holds the work. */
  setSavedPath: (id: DocId, path: string, stamp?: FileStamp | null) => void;
  /** Before the first timed save. The saved file and the copy are the same. */
  startTimedSave: (id: DocId, base: BaseCopy) => void;
  /** After a timed save. A document that closed, or that has another base
   * copy or none, stays as it is. */
  finishTimedSave: (id: DocId, result: FinishedTimedSave) => void;
  /** The pending work is gone. The tab shows the saved file again, with what
   * the last timed save put into it. */
  dropTimedSave: (id: DocId) => void;
  recoverFiles: (id: DocId, files: RecoveredFiles) => void;
  setFileNews: (id: DocId, news: FileNews | undefined) => void;
  /** The tab reads its file again: something else wrote it. */
  showNewerFile: (id: DocId, stamp: FileStamp) => void;
  close: (id: DocId) => void;
}

/** The documents with `change` made to `id`; the same ones when it is closed. */
function changed(
  documents: Map<DocId, OpenDocument>,
  id: DocId,
  change: (doc: OpenDocument) => OpenDocument,
): Map<DocId, OpenDocument> {
  const doc = documents.get(id);
  return doc === undefined ? documents : new Map(documents).set(id, change(doc));
}

function withNextRevision(doc: OpenDocument): OpenDocument {
  return { ...doc, savedRevision: (doc.savedRevision ?? 0) + 1 };
}

const NOTHING_WRITTEN: TimedWork = { annotations: [], formValues: null, refs: [] };

export const useDocuments = create<DocState>((set) => ({
  documents: new Map(),
  activeDocId: null,
  saveCount: 0,
  add: (doc) =>
    set((s) => {
      const m = new Map(s.documents);
      m.set(doc.id, doc);
      return { documents: m, activeDocId: doc.id };
    }),
  setActive: (id) => set({ activeDocId: id }),
  markDirty: (id, dirty) =>
    set((s) => ({ documents: changed(s.documents, id, (doc) => ({ ...doc, dirty })) })),
  setSavedPath: (id, path, stamp = null) =>
    set((s) => ({
      documents: changed(s.documents, id, (doc) =>
        withNextRevision({
          ...doc,
          savedPath: path,
          savedStamp: stamp,
          timedSave: undefined,
          fileNews: undefined,
        }),
      ),
      saveCount: s.saveCount + 1,
    })),
  startTimedSave: (id, base) =>
    set((s) => ({
      documents: changed(s.documents, id, (doc) => ({
        ...doc,
        timedSave: {
          basePath: base.path,
          baseStamp: base.stamp,
          written: NOTHING_WRITTEN,
          savedAt: null,
        },
      })),
    })),
  finishTimedSave: (id, { basePath, written, savedAt, stamp }) =>
    set((s) => ({
      documents: changed(s.documents, id, (doc) =>
        doc.timedSave?.basePath === basePath
          ? { ...doc, savedStamp: stamp, timedSave: { ...doc.timedSave, written, savedAt } }
          : doc,
      ),
      saveCount: s.saveCount + 1,
    })),
  dropTimedSave: (id) =>
    set((s) => ({
      documents: changed(s.documents, id, (doc) =>
        doc.timedSave === undefined ? doc : withNextRevision({ ...doc, timedSave: undefined }),
      ),
    })),
  recoverFiles: (id, { saved, timedSave }) =>
    set((s) => ({
      documents: changed(s.documents, id, (doc) =>
        withNextRevision({
          ...doc,
          savedPath: saved?.path,
          savedStamp: saved ? saved.stamp : doc.savedStamp,
          timedSave,
        }),
      ),
    })),
  setFileNews: (id, news) =>
    set((s) => {
      if (s.documents.get(id)?.fileNews === news) return s;
      const documents = changed(s.documents, id, (doc) => ({ ...doc, fileNews: news }));
      return { documents, saveCount: s.saveCount + 1 };
    }),
  showNewerFile: (id, stamp) =>
    set((s) => ({
      documents: changed(s.documents, id, (doc) =>
        withNextRevision({
          ...doc,
          savedStamp: stamp,
          timedSave: undefined,
          fileNews: undefined,
        }),
      ),
      saveCount: s.saveCount + 1,
    })),
  close: (id) => {
    // Plan 119 p1c: typed AcroForm values belong to the open document. Plan
    // 177 A3 P4: so do the items that a timed save left pending. The file
    // holds them, and a later open of it must not show them a second time.
    clearPendingWork(id);
    set((s) => {
      const m = new Map(s.documents);
      m.delete(id);
      return {
        documents: m,
        activeDocId: s.activeDocId === id ? null : s.activeDocId,
      };
    });
  },
}));
