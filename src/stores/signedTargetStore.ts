// Plan 177 A5, controller call 27: the question of a save whose target holds
// a signature that must stay. `pickTarget.ts` asks it, and
// `SignedTargetDialog` shows it. One question at a time: a new one replaces an
// open one, which then answers "cancel".
import { create } from "zustand";

/** "other-name": the file dialog opens again. "cancel": no save. */
export type SignedTargetAnswer = "other-name" | "cancel";

interface SignedTargetState {
  pending: { path: string; answer: (answer: SignedTargetAnswer) => void } | null;
  ask: (path: string) => Promise<SignedTargetAnswer>;
}

export const useSignedTarget = create<SignedTargetState>((set, get) => ({
  pending: null,
  ask: (path) => {
    get().pending?.answer("cancel");
    return new Promise((resolve) => {
      const answer = (value: SignedTargetAnswer) => {
        if (get().pending === pending) set({ pending: null });
        resolve(value);
      };
      const pending = { path, answer };
      set({ pending });
    });
  },
}));
