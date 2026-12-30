// Plan 177 A5, controller call 27: the question of a save whose target holds
// a signature that must stay. A6, call 33: also of a save whose target is newer
// than the tab. `pickTarget.ts` asks it, and `SignedTargetDialog` shows it. One
// question at a time: a new one replaces an open one, which then answers
// "cancel".
import { create } from "zustand";

/** Why the file at the target should stay. */
export type KeptReason = "signed" | "newer";

/** "other-name": the file dialog opens again. "replace": only for a newer file.
 * "cancel": no save. */
export type SignedTargetAnswer = "other-name" | "replace" | "cancel";

interface SignedTargetState {
  pending: {
    path: string;
    reason: KeptReason;
    answer: (answer: SignedTargetAnswer) => void;
  } | null;
  ask: (path: string, reason: KeptReason) => Promise<SignedTargetAnswer>;
}

export const useSignedTarget = create<SignedTargetState>((set, get) => ({
  pending: null,
  ask: (path, reason) => {
    get().pending?.answer("cancel");
    return new Promise((resolve) => {
      const answer = (value: SignedTargetAnswer) => {
        if (get().pending === pending) set({ pending: null });
        resolve(value);
      };
      const pending = { path, reason, answer };
      set({ pending });
    });
  },
}));
