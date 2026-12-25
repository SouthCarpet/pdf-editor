// OCR of an open document (plan 177 A4): the run of each document and its
// result. It is a store, so that a run goes on while the user looks at
// another tab. `lib/documentOcr.ts` changes it.
import { create } from "zustand";
import type { OcrPages, OcrResult } from "@/bindings";
import type { DocId } from "@/stores/documentStore";
import type { CommandError } from "@/lib/workFiles";

export interface OcrRun {
  kind: "run";
  jobId: string;
  pages: OcrPages;
  /** False while the user picks the file and while an earlier save runs.
   * True when the run holds the save queue. */
  reading: boolean;
  /** The pages that are done; null before the first message of Rust. */
  progress: { done: number; total: number } | null;
  cancelled: boolean;
}

export type OcrState =
  | OcrRun
  | { kind: "done"; result: OcrResult; outputPath: string }
  | { kind: "failed"; error: CommandError };

interface OcrRunState {
  byDoc: Readonly<Record<DocId, OcrState | undefined>>;
  /** The saves and prints of the user that wait in the save queue. */
  waitingSaves: Readonly<Record<DocId, number>>;
  set: (docId: DocId, state: OcrState | undefined) => void;
  /** Changes the run `jobId`. A run that ended stays as it is. */
  changeRun: (docId: DocId, jobId: string, change: Partial<OcrRun>) => void;
  countWaiting: (docId: DocId, change: 1 | -1) => void;
}

export const useOcrRuns = create<OcrRunState>((set) => ({
  byDoc: {},
  waitingSaves: {},
  set: (docId, state) => set((s) => ({ byDoc: { ...s.byDoc, [docId]: state } })),
  changeRun: (docId, jobId, change) =>
    set((s) => {
      const run = s.byDoc[docId];
      if (run?.kind !== "run" || run.jobId !== jobId) return s;
      return { byDoc: { ...s.byDoc, [docId]: { ...run, ...change } } };
    }),
  countWaiting: (docId, change) =>
    set((s) => ({
      waitingSaves: { ...s.waitingSaves, [docId]: (s.waitingSaves[docId] ?? 0) + change },
    })),
}));

export function ocrRunOf(docId: DocId): OcrRun | undefined {
  const state = useOcrRuns.getState().byDoc[docId];
  return state?.kind === "run" ? state : undefined;
}

/** True while OCR of the document runs, or its file dialog is open. */
export function useIsOcrRunning(docId: DocId): boolean {
  return useOcrRuns((s) => s.byDoc[docId]?.kind === "run");
}
