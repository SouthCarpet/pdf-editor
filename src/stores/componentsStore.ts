// Settings, section Components. The state lives here and not in the screen: a
// download and the LibreOffice install go on when the user leaves Settings.
import { Channel } from "@tauri-apps/api/core";
import { create } from "zustand";
import {
  commands,
  type LibreOfficeInstall,
  type OcrDownload,
  type OcrLanguageOverview,
} from "@/bindings";
import { commandErrorText } from "@/lib/saveError";
import { useOcrBackendsStore } from "./ocrBackendsStore";

/** A failed download; `error` is a command that gave no answer. */
export type DownloadFailure = Omit<OcrDownload, "status"> & {
  status: Exclude<OcrDownload["status"], "installed" | "cancelled"> | "error";
};

export type LibreOfficeFailure = Omit<LibreOfficeInstall, "status"> & {
  status: Exclude<LibreOfficeInstall["status"], "installed"> | "error";
};

/** The end of the last action, for the screen reader. */
export type ComponentsEvent = {
  outcome: "installed" | "cancelled" | "failed";
  /** A language code, or null for LibreOffice. */
  code: string | null;
};

type ComponentsState = {
  overview: OcrLanguageOverview | null;
  listError: string | null;
  /** The percent of each download that runs, by language code. */
  percents: Record<string, number>;
  failures: Record<string, DownloadFailure>;
  adding: boolean;
  addError: string | null;
  /** Null until Rust answers. */
  libreOffice: boolean | null;
  installingLibreOffice: boolean;
  libreOfficeFailure: LibreOfficeFailure | null;
  lastEvent: ComponentsEvent | null;
  load: () => Promise<void>;
  installLanguage: (code: string) => Promise<void>;
  cancelLanguage: (code: string) => void;
  addLanguage: (path: string) => Promise<void>;
  installLibreOffice: () => Promise<void>;
};

const jobId = (code: string) => `ocr-language-${code}`;

function without<T>(record: Record<string, T>, key: string): Record<string, T> {
  return Object.fromEntries(Object.entries(record).filter(([name]) => name !== key));
}

const failed = (error: unknown) => ({
  status: "error" as const,
  detail: commandErrorText(error),
});

async function download(
  code: string,
  onPercent: (percent: number) => void
): Promise<OcrDownload | DownloadFailure> {
  const channel = new Channel<number>();
  channel.onmessage = onPercent;
  try {
    const result = await commands.downloadOcrLanguage(code, jobId(code), channel);
    return result.status === "ok" ? result.data : failed(result.error);
  } catch (error) {
    return failed(error);
  }
}

async function runLibreOfficeInstall(): Promise<LibreOfficeInstall | LibreOfficeFailure> {
  try {
    const result = await commands.installLibreoffice();
    return result.status === "ok" ? result.data : failed(result.error);
  } catch (error) {
    return failed(error);
  }
}

export const useComponentsStore = create<ComponentsState>((set, get) => {
  /** The lists of all screens after a new language file. */
  const readAgain = () => Promise.all([get().load(), useOcrBackendsStore.getState().load()]);

  return {
    overview: null,
    listError: null,
    percents: {},
    failures: {},
    adding: false,
    addError: null,
    libreOffice: null,
    installingLibreOffice: false,
    libreOfficeFailure: null,
    lastEvent: null,
    load: async () => {
      const [languages, office] = await Promise.all([
        commands.listOcrLanguages(),
        commands.libreofficeInstalled(),
      ]);
      if (languages.status === "ok") set({ overview: languages.data, listError: null });
      else set({ listError: commandErrorText(languages.error) });
      if (office.status === "ok") set({ libreOffice: office.data });
    },
    installLanguage: async (code) => {
      if (code in get().percents) return;
      set((state) => ({
        percents: { ...state.percents, [code]: 0 },
        failures: without(state.failures, code),
        lastEvent: null,
      }));
      const result = await download(code, (percent) =>
        set((state) =>
          code in state.percents ? { percents: { ...state.percents, [code]: percent } } : state
        )
      );
      if (result.status === "installed") await readAgain();
      set((state) => ({ percents: without(state.percents, code) }));
      if (result.status === "installed" || result.status === "cancelled") {
        set({ lastEvent: { outcome: result.status, code } });
        return;
      }
      const failure = { ...result, status: result.status };
      set((state) => ({
        failures: { ...state.failures, [code]: failure },
        lastEvent: { outcome: "failed", code },
      }));
    },
    cancelLanguage: (code) => void commands.cancelJob(jobId(code)),
    addLanguage: async (path) => {
      set({ adding: true, addError: null, lastEvent: null });
      const result = await commands.addOcrLanguage(path);
      if (result.status === "ok") {
        await readAgain();
        set((state) => ({
          failures: without(state.failures, result.data),
          lastEvent: { outcome: "installed", code: result.data },
        }));
      } else {
        set({ addError: commandErrorText(result.error) });
      }
      set({ adding: false });
    },
    installLibreOffice: async () => {
      if (get().installingLibreOffice) return;
      set({ installingLibreOffice: true, libreOfficeFailure: null, lastEvent: null });
      const result = await runLibreOfficeInstall();
      set({ installingLibreOffice: false });
      if (result.status === "installed") {
        set({ libreOffice: true, lastEvent: { outcome: "installed", code: null } });
        return;
      }
      set({
        libreOfficeFailure: { ...result, status: result.status },
        lastEvent: { outcome: "failed", code: null },
      });
    },
  };
});
