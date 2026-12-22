import { create } from "zustand";
import { commands, type UpdateCheck, type UpdateInstall, type UpdatePrefs } from "@/bindings";
import { commandErrorDetail } from "@/lib/saveError";
import { unsavedDocIds } from "@/lib/unsavedWork";
import { isNewerVersion } from "@/lib/version";
import { useCloseGuard } from "./closeGuardStore";

/** Where a check comes from. A start check stays silent: it only marks a
 * found update with the quiet "Update available" line in the header.
 * "start" and "about" are automatic: they wait until the user has answered
 * the first-start question. "manual" is a click of the user. */
export type CheckTrigger = "start" | "about" | "manual";

/** The Update button: idle, downloading and checking the setup, or
 * starting it (the app exits right after a successful start). */
export type InstallPhase = "idle" | "downloading" | "starting";

type UpdateState = {
  /** The effective consent (on by default); null until loaded from the
   * backend. */
  enabled: boolean | null;
  /** The user has answered the first-start question. While false, no
   * automatic check runs. */
  answered: boolean;
  consentError: string | null;
  savingConsent: boolean;
  result: UpdateCheck | null;
  checking: boolean;
  checkedAt: number | null;
  /** The last check found a newer release. The header shows it as a quiet
   * line while `isNoticeShown` is true, never as a dialog. */
  updateFlag: boolean;
  /** The version of the last check that found one. */
  foundVersion: string | null;
  /** "Skip this version": no line until a newer version is found. */
  skippedVersion: string | null;
  /** "Don't show again": no line at all. The checks still run. */
  noticeHidden: boolean;
  /** "Remind me later": no line in this app run. Never stored. */
  noticeDismissed: boolean;
  /** React StrictMode runs the start effect twice in development; one
   * start check per app run is the contract. */
  startRequested: boolean;
  installPhase: InstallPhase;
  /** The last download or start answer; null before the first click. */
  installResult: UpdateInstall | null;
  /** Loads the stored choices; a failed load counts as off. */
  loadPrefs: () => Promise<void>;
  setEnabled: (enabled: boolean) => Promise<void>;
  /** Stores the answer of the first-start line. A yes then runs the start
   * check that waited for it. Resolves null, or the reason why the answer
   * was not stored; the question then stays open. */
  answerFirstStart: (enabled: boolean) => Promise<string | null>;
  check: (trigger: CheckTrigger) => Promise<void>;
  remindLater: () => void;
  /** The two stored choices of the notice hide it at once. They resolve
   * null, or the reason why the choice was not stored. */
  skipVersion: () => Promise<string | null>;
  setNoticeHidden: (hidden: boolean) => Promise<string | null>;
  /** Downloads and verifies the setup of the release the check found.
   * Resolves true when the setup is ready to start. With unsaved work the
   * close dialog asks first; "Cancel" resolves false. */
  downloadUpdate: () => Promise<boolean>;
  /** Starts the verified setup; the backend exits the app after that. With
   * unsaved work the close dialog asks first. */
  startUpdate: () => Promise<void>;
};

function errorText(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

function installFailure(error: unknown): UpdateInstall {
  return { status: "start_failed", version: null, detail: errorText(error) };
}

/** Plan 177 A1 (spec 6.8, R14): the setup closes PDF Editor, so the close
 * dialog asks about unsaved work first. True when the update may go on;
 * with no unsaved work nothing asks. */
async function unsavedWorkIsSafe(): Promise<boolean> {
  return (await useCloseGuard.getState().request("update", unsavedDocIds())) === "proceed";
}

/** The backend did not answer: off, and nobody is asked. */
const UNUSABLE_PREFS: UpdatePrefs = {
  enabled: false,
  answered: true,
  skipped_version: null,
  notice_hidden: false,
};

/** True when the header shows "Update available". Settings, About shows a
 * found update whatever this says. */
export function isNoticeShown(state: UpdateState): boolean {
  if (!state.updateFlag || state.noticeHidden || state.noticeDismissed) return false;
  return (
    state.skippedVersion === null || isNewerVersion(state.foundVersion ?? "", state.skippedVersion)
  );
}

/** The state that a check result changes, whatever started the check. */
function found(result: UpdateCheck) {
  const updateFlag = result.status === "available";
  return updateFlag ? { updateFlag, foundVersion: result.latest_version } : { updateFlag };
}

/** Null when the command stored the value, else the reason for the user. */
async function storeError(
  command: Promise<{ status: "ok" } | { status: "error"; error: unknown }>
): Promise<string | null> {
  try {
    const result = await command;
    return result.status === "ok" ? null : commandErrorDetail(result.error);
  } catch (error) {
    return errorText(error);
  }
}

export const useUpdateStore = create<UpdateState>((set, get) => ({
  enabled: null,
  answered: false,
  consentError: null,
  savingConsent: false,
  result: null,
  checking: false,
  checkedAt: null,
  updateFlag: false,
  foundVersion: null,
  skippedVersion: null,
  noticeHidden: false,
  noticeDismissed: false,
  startRequested: false,
  installPhase: "idle",
  installResult: null,
  loadPrefs: async () => {
    const result = await commands.getUpdatePrefs().catch(() => null);
    const prefs = result?.status === "ok" ? result.data : UNUSABLE_PREFS;
    set({
      enabled: prefs.enabled,
      answered: prefs.answered,
      skippedVersion: prefs.skipped_version,
      noticeHidden: prefs.notice_hidden,
    });
  },
  setEnabled: async (enabled) => {
    set({ savingConsent: true, consentError: null });
    const consentError = await storeError(commands.setUpdateCheckEnabled(enabled));
    if (consentError !== null) {
      set({ savingConsent: false, consentError });
      return;
    }
    set({ savingConsent: false, enabled, answered: true });
    if (enabled) await get().check("manual");
  },
  answerFirstStart: async (enabled) => {
    set({ savingConsent: true, consentError: null });
    const error = await storeError(commands.setUpdateCheckEnabled(enabled));
    if (error !== null) {
      set({ savingConsent: false });
      return error;
    }
    set({ savingConsent: false, enabled, answered: true });
    if (enabled) void get().check("start");
    return null;
  },
  check: async (trigger) => {
    if (get().checking) return;
    if (trigger === "start") {
      if (get().startRequested) return;
      set({ startRequested: true });
    }
    if (get().enabled === null) await get().loadPrefs();
    if (!get().enabled) return;
    if (trigger !== "manual" && !get().answered) {
      // The answer to the question starts this check again.
      if (trigger === "start") set({ startRequested: false });
      return;
    }
    set({ checking: true });
    const result: UpdateCheck = await commands.checkForUpdate().catch((error: unknown) => ({
      status: "connection_error" as const,
      current_version: "",
      latest_version: null,
      tag: null,
      release_url: null,
      detail: errorText(error),
    }));
    if (trigger === "start") {
      // Silent: no status line, no error, only the header line when an
      // update exists.
      set({ checking: false, ...found(result) });
      return;
    }
    set({
      checking: false,
      result,
      checkedAt: Date.now(),
      ...found(result),
    });
  },
  remindLater: () => set({ noticeDismissed: true }),
  skipVersion: async () => {
    const version = get().foundVersion;
    set({ noticeDismissed: true });
    const error = await storeError(commands.setSkippedVersion(version));
    if (error === null) set({ skippedVersion: version });
    return error;
  },
  setNoticeHidden: async (hidden) => {
    if (hidden) set({ noticeDismissed: true });
    const error = await storeError(commands.setUpdateNoticeHidden(hidden));
    if (error === null) set({ noticeHidden: hidden, noticeDismissed: hidden });
    return error;
  },
  downloadUpdate: async () => {
    const tag = get().result?.tag;
    if (!tag || get().installPhase !== "idle") return false;
    if (!(await unsavedWorkIsSafe())) return false;
    set({ installPhase: "downloading", installResult: null });
    const result = await commands.downloadUpdate(tag).catch(installFailure);
    set({ installPhase: "idle", installResult: result });
    return result.status === "ready";
  },
  startUpdate: async () => {
    if (get().installPhase !== "idle") return;
    // Work typed during the download is asked about again.
    if (!(await unsavedWorkIsSafe())) return;
    set({ installPhase: "starting" });
    const result = await commands.installUpdate().catch(installFailure);
    set({ installPhase: result.status === "started" ? "starting" : "idle", installResult: result });
  },
}));
