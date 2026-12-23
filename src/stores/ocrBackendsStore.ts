import { create } from "zustand";
import { commands, type OcrBackendInfo } from "@/bindings";

type OcrBackendsState = {
  /** The OCR engines with their languages; empty until Rust answers. */
  backends: OcrBackendInfo[];
  load: () => Promise<void>;
};

/** One copy for every screen: a language that Settings adds shows everywhere. */
export const useOcrBackendsStore = create<OcrBackendsState>((set) => ({
  backends: [],
  load: async () => {
    try {
      set({ backends: await commands.listOcrBackends() });
    } catch {
      // No Tauri (a browser preview): the list stays as it is.
    }
  },
}));
