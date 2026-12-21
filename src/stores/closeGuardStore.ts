// Plan 050 task D2-UX-2 (R2/R3), plan 177 A1 (spec 6.8, R14): shared state
// for the unsaved-changes dialog. A caller asks with a reason and the
// documents, and waits for the answer. One request at a time: a new request
// replaces an open one, and the open one answers "cancel".
import { create } from "zustand";
import type { DocId } from "./documentStore";

/** Why the dialog opens: close a tab, close the window, or install an update. */
export type CloseReason = "tab" | "window" | "update";

/** "proceed": the work was saved or discarded. "cancel": nothing changed. */
export type CloseAnswer = "proceed" | "cancel";

export interface CloseGuardPending {
  reason: CloseReason;
  docIds: DocId[];
  /** Gives the answer to the caller and closes the dialog. */
  answer: (answer: CloseAnswer) => void;
}

interface CloseGuardState {
  pending: CloseGuardPending | null;
  /** Asks about the unsaved work of `docIds`. Answers "proceed" at once
   * when `docIds` is empty. */
  request: (reason: CloseReason, docIds: DocId[]) => Promise<CloseAnswer>;
  /** Closes the dialog; the open request answers "cancel". */
  dismiss: () => void;
}

export const useCloseGuard = create<CloseGuardState>((set, get) => ({
  pending: null,
  request: (reason, docIds) => {
    if (docIds.length === 0) return Promise.resolve("proceed");
    get().pending?.answer("cancel");
    return new Promise<CloseAnswer>((resolve) => {
      const pending: CloseGuardPending = {
        reason,
        docIds,
        answer: (answer) => {
          if (get().pending === pending) set({ pending: null });
          resolve(answer);
        },
      };
      set({ pending });
    });
  },
  dismiss: () => get().pending?.answer("cancel"),
}));
