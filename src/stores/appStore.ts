import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";
import type { AppLanguage } from "@/lib/languages";

/** Same value as `ZOOM_DEFAULT` in workspaceStore (1 = 100%). Kept as a
 * literal here so this persist store does not import the workspace store. */
const DEFAULT_ZOOM = 1;

/** Settings-page zoom choices. The workspace zoom control itself steps by
 * `ZOOM_STEP` (10 points); this list is the T4.2 percent set. */
export const DEFAULT_ZOOM_PRESETS = [0.5, 0.75, 1, 1.25, 1.5, 2] as const;

interface AppState {
  /** The language that the user chose; `null` while nobody chose one. The
   * language on screen is `i18n.resolvedLanguage`. */
  language: AppLanguage | null;
  defaultSaveFolder: string | null;
  defaultZoom: number;
  openLastDocumentAtStart: boolean;
  /** Seconds between dirty autosaves of pending fills. T4.3. */
  autosaveIntervalSec: number;
  /** Minutes between two timed saves into the user's file; 0 is off. Read
   * through `fileAutosaveMinutes`, which corrects a damaged value. */
  autosaveToFileIntervalMin: number;
  /** The keys that the user changed, by command. Read through
   * `lib/shortcutRegistry`, which leaves out what is damaged. */
  shortcuts: Readonly<Record<string, unknown>>;
  /** The OCR languages of the last run of an open document, as `slk` or
   * `slk+eng`; `null` before the first one. */
  ocrLanguage: string | null;
  setOcrLanguage: (languages: string) => void;
  setShortcuts: (shortcuts: Record<string, unknown>) => void;
  setLanguage: (l: AppLanguage) => void;
  setDefaultSaveFolder: (folder: string | null) => void;
  setDefaultZoom: (z: number) => void;
  setOpenLastDocumentAtStart: (on: boolean) => void;
  setAutosaveIntervalSec: (sec: number) => void;
  setAutosaveToFileIntervalMin: (minutes: number) => void;
}

/** Plan 119 removed the "strict privacy" switch: it never gated a network
 * path, and the update consent in Settings > Updates is the only network
 * control. An old blob still carries `privacyStrict`; drop it so it is not
 * stored again. Kaliber r4 made `ThemeProvider` the one owner of the theme
 * (key `kaliber-theme`), so the old `theme` copy goes too. */
function withoutRetiredKeys(persisted: unknown): Partial<AppState> {
  const rest: Record<string, unknown> = { ...(persisted as Record<string, unknown> | undefined) };
  delete rest.privacyStrict;
  delete rest.theme;
  return rest as Partial<AppState>;
}

/** `localStorage` that never throws: a refused write keeps the value for
 * this run only, and the app goes on. */
const tolerantStorage = {
  getItem: (name: string) => localStorage.getItem(name),
  setItem: (name: string, value: string) => {
    try {
      localStorage.setItem(name, value);
    } catch {
      // Full or blocked storage.
    }
  },
  removeItem: (name: string) => localStorage.removeItem(name),
};

export const useAppStore = create<AppState>()(
  persist(
    (set) => ({
      language: null,
      defaultSaveFolder: null,
      defaultZoom: DEFAULT_ZOOM,
      openLastDocumentAtStart: false,
      autosaveIntervalSec: 10,
      autosaveToFileIntervalMin: 5,
      shortcuts: {},
      ocrLanguage: null,
      setOcrLanguage: (languages) => set({ ocrLanguage: languages }),
      setShortcuts: (shortcuts) => set({ shortcuts }),
      setLanguage: (l) => set({ language: l }),
      setDefaultSaveFolder: (folder) => set({ defaultSaveFolder: folder }),
      setDefaultZoom: (z) => set({ defaultZoom: z }),
      setOpenLastDocumentAtStart: (on) => set({ openLastDocumentAtStart: on }),
      setAutosaveIntervalSec: (sec) => set({ autosaveIntervalSec: sec }),
      setAutosaveToFileIntervalMin: (minutes) => set({ autosaveToFileIntervalMin: minutes }),
    }),
    {
      name: "pdf-editor-app",
      storage: createJSONStorage(() => tolerantStorage),
      // Shallow merge, not migrate: an old blob missing the T4.2 / T4.3
      // fields keeps those keys from current-state defaults.
      merge: (persisted, current) => ({
        ...current,
        ...withoutRetiredKeys(persisted),
      }),
    },
  ),
);

// A second tab of the interface wrote its choices: read them, so that this one
// does not write its older copy back.
window.addEventListener("storage", (event) => {
  if (event.key === "pdf-editor-app") void useAppStore.persist.rehydrate();
});
