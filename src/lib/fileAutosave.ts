// Plan 177 A3 P4: saves the open documents into their files on a timer.
//
// A document is due one interval after its first unsaved change. It must
// have a saved file from this session (owner decision Q-1), so the app never
// writes into a file that the user did not choose with Save. The timer never
// opens a dialog, and a good save says nothing.
import i18n from "@/i18n";
import { toast } from "@/components/ui/toast";
import { useAppStore } from "@/stores/appStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { useDocuments, type DocId, type OpenDocument } from "@/stores/documentStore";
import { hasPanelDraft } from "@/hooks/usePanelDraft";
import { saveAsAction, saveErrorText } from "@/lib/documentSave";
import { fileOnDisk } from "@/lib/documentFiles";
import { deleteUnusedBaseCopy } from "@/lib/recoveryRecord";
import { runInSaveQueue } from "@/lib/saveQueue";
import { hasPendingWork } from "@/lib/saveSnapshot";
import { timedSaveNow, type TimedSaveResult } from "@/lib/timedSave";

/** The choices of the setting, in minutes. */
export const FILE_AUTOSAVE_MINUTES = [1, 2, 5, 10, 15, 30, 60, 120, 240] as const;
export const FILE_AUTOSAVE_OFF = 0;
const DEFAULT_MINUTES = 5;
const TICK_MS = 5_000;

/** The stored setting. A damaged value is the default. */
export function fileAutosaveMinutes(stored: unknown): number {
  const choices: readonly unknown[] = [FILE_AUTOSAVE_OFF, ...FILE_AUTOSAVE_MINUTES];
  return choices.includes(stored) ? (stored as number) : DEFAULT_MINUTES;
}

/** What the timer knows about one document and one version of its file. */
interface Watch {
  revision: number;
  /** The start of the interval; null while nothing waits for a save. */
  since: number | null;
  /** The file has a signature, so there is no other try. */
  signed: boolean;
  /** The user knows that the last timed save failed. */
  told: boolean;
}

/** Starts the timer. The result stops it. */
export function startFileAutosave(): () => void {
  const watches = new Map<DocId, Watch>();
  const running = new Set<DocId>();

  async function run(docId: DocId, watch: Watch): Promise<void> {
    running.add(docId);
    try {
      const result = await runInSaveQueue(docId, async () =>
        mustWait(docId) ? null : timedSaveNow(docId),
      );
      if (result !== null) endTry(docId, watch, result);
    } finally {
      running.delete(docId);
    }
  }

  function tick(): void {
    const minutes = fileAutosaveMinutes(useAppStore.getState().autosaveToFileIntervalMin);
    const { documents } = useDocuments.getState();
    for (const docId of watches.keys()) if (!documents.has(docId)) watches.delete(docId);
    if (minutes === FILE_AUTOSAVE_OFF) return watches.clear();
    for (const doc of documents.values()) {
      const watch = watchOf(doc, watches);
      const isDue = hasWaited(doc, watch, minutes * 60_000);
      if (isDue && !running.has(doc.id) && !mustWait(doc.id)) void run(doc.id, watch);
    }
  }

  const timer = window.setInterval(tick, TICK_MS);
  return () => window.clearInterval(timer);
}

/** A manual save makes a new version of the file, and all starts again. */
function watchOf(doc: OpenDocument, watches: Map<DocId, Watch>): Watch {
  const revision = doc.savedRevision ?? 0;
  const known = watches.get(doc.id);
  if (known?.revision === revision) return known;
  const watch: Watch = { revision, since: null, signed: false, told: false };
  watches.set(doc.id, watch);
  return watch;
}

/** The time is compared and not counted, so one save runs after a sleep of
 * some hours. A clock that went back starts the interval again. */
function hasWaited(doc: OpenDocument, watch: Watch, intervalMs: number): boolean {
  if (doc.savedPath === undefined || watch.signed || !hasPendingWork(doc.id)) {
    watch.since = null;
    return false;
  }
  const now = Date.now();
  if (watch.since === null || now < watch.since) watch.since = now;
  return now - watch.since >= intervalMs;
}

/**
 * True while a due save must not run:
 * - a panel holds a draft that the save cannot write;
 * - the close question is open: the user is about to decide what the file
 *   gets, and the question names the time of the last timed save.
 */
function mustWait(docId: DocId): boolean {
  const doc = useDocuments.getState().documents.get(docId);
  if (doc === undefined || doc.dirty || hasPanelDraft(docId)) return true;
  return useCloseGuard.getState().pending !== null;
}

/** The next try comes one full interval later. The user gets one message
 * when the timed save stops, and no other one until it works again. */
function endTry(docId: DocId, watch: Watch, result: TimedSaveResult): void {
  watch.since = null;
  if (result.outcome === "saved") watch.told = false;
  if (result.outcome === "signed") {
    watch.signed = true;
    toast({
      title: stoppedTitle(docId),
      description: i18n.t("workspace:file_autosave.signed"),
    });
  }
  if (result.outcome === "failed" && !watch.told) {
    watch.told = true;
    toast({
      variant: "destructive",
      title: stoppedTitle(docId),
      description: saveErrorText(result.error),
      action: saveAsAction(docId, result.error),
    });
  }
}

function stoppedTitle(docId: DocId): string {
  const name = fileOnDisk(docId).split(/[\\/]/).pop();
  return i18n.t("workspace:file_autosave.stopped", { name });
}

/** Deletes each base copy that no open document uses any more: after a
 * manual save, a discard and the close of the tab. The result stops it. */
export function startBaseCopyCleanup(): () => void {
  return useDocuments.subscribe((state, before) => {
    if (state.documents === before.documents) return;
    for (const [docId, doc] of before.documents) {
      const basePath = doc.timedSave?.basePath;
      if (basePath === undefined) continue;
      if (state.documents.get(docId)?.timedSave?.basePath === basePath) continue;
      void deleteUnusedBaseCopy(docId, basePath);
    }
  });
}
