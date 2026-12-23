// Plan 062 T4.3: autosave of pending fills (annotations + filled marks).
//
// Pure decisions live here so they can be tested without mounting the
// workspace. The thin effect (`useDocumentAutosave`) rate-limits the record
// (`@/lib/recoveryRecord`) while a document has pending fills, and flushes
// immediately on window blur / `visibilitychange` hidden. Recovery (offer,
// never auto-apply) lives in `DocumentAutosave.tsx`. The timed save into the
// user's file is another thing: `@/lib/fileAutosave`.
import { useEffect, useRef } from "react";
import { useAnnotations } from "@/stores/annotationsStore";
import { clearAnnotationFieldLinks, linkAnnotationToFilledField } from "@/stores/annotationHistory";
import { useAppStore } from "@/stores/appStore";
import { useDocuments } from "@/stores/documentStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { historyStore } from "@/stores/historyStore";
import {
  deserializeFilledMarks,
  hasPendingFills,
  putRecoveryRecord,
  type AutosaveRecord,
  type RestorePlan,
} from "@/lib/recoveryRecord";
import { markFieldFilled, unmarkFieldForClientId } from "./filledFieldsState";

export {
  AUTOSAVE_VERSION,
  deserializeFilledMarks,
  hasPendingFills,
  parseAutosaveRecord,
  serializeFilledMarks,
  serializePendingState,
  type AutosaveRecord,
} from "@/lib/recoveryRecord";

export const DEFAULT_AUTOSAVE_INTERVAL_SEC = 10;

/** Write when dirty and either forced (blur) or the interval has elapsed
 * since `lastSavedAt`. A null `lastSavedAt` is treated as elapsed (first
 * write). Nothing is written while not dirty, including on blur. */
export function autosaveScheduler(
  now: number,
  lastSavedAt: number | null,
  dirty: boolean,
  intervalMs: number,
  force = false,
): boolean {
  if (!dirty) return false;
  if (force) return true;
  if (lastSavedAt === null) return true;
  return now - lastSavedAt >= intervalMs;
}

/**
 * Offer recovery when a v1 record exists and is newer than the file. A
 * record that names a base copy is always offered: the items go onto that
 * copy, so a newer opened file cannot hold them twice (plan 177 A3 P4).
 * When `fileMtime` is null the mtime could not be read (no permission,
 * `stat` failed, or the platform left mtime empty) and any record is
 * offered. Equal timestamps are treated as stale (the file was saved at
 * or after the autosave).
 */
export function shouldOfferRecovery(
  record: AutosaveRecord | null,
  fileMtime: number | null,
): boolean {
  if (record === null) return false;
  if (fileMtime === null || record.basePath !== undefined) return true;
  return record.savedAt > fileMtime;
}

/** Rebuilds the annotation-to-filled-field links a restore would otherwise
 * lose (plan 062 final fix wave F5). `linkAnnotationToFilledField` is only
 * ever called live, while the user fills a field; a crash-recovery restore
 * skipped it, so Delete and undo on a restored fill never updated the
 * detected-field overlay. Detected-field ids carry their page
 * (`"{page_index}:{ordinal}"`), so each link can be rebuilt against the
 * exact page it belongs to, the same key format `Workspace.tsx` uses. */
function relinkFilledFields(docPath: string, fieldIdByClientId: Record<string, string>): void {
  for (const [clientId, fieldId] of Object.entries(fieldIdByClientId)) {
    const pageIndex = fieldId.slice(0, fieldId.indexOf(":"));
    const pageKey = `${docPath}\u0000${pageIndex}`;
    linkAnnotationToFilledField(docPath, clientId, {
      mark: () =>
        useFilledFields
          .getState()
          .setFilled(docPath, (current) => markFieldFilled(current, pageKey, fieldId, clientId)),
      unmark: () =>
        useFilledFields
          .getState()
          .setFilled(docPath, (current) => unmarkFieldForClientId(current, pageKey, clientId)),
    });
  }
}

/** Undo history starts empty after a restore: the snapshot is the new
 * baseline, so Ctrl+Z must not walk back into the pre-crash session. The
 * restored work counts as unsaved by itself (`hasUnsavedWork`). */
export function restoreAutosaveRecord(
  docPath: string,
  record: AutosaveRecord,
  plan: RestorePlan = { kind: "original" },
): void {
  if (plan.kind === "blocked") return;
  if (plan.kind === "files") useDocuments.getState().recoverFiles(docPath, plan);
  useAnnotations.setState((state) => ({
    byDoc: { ...state.byDoc, [docPath]: record.annotations },
  }));
  useFilledFields.getState().restore(docPath, deserializeFilledMarks(record.filledMarks));
  historyStore.getState().clear(docPath);
  clearAnnotationFieldLinks(docPath);
  relinkFilledFields(docPath, record.filledMarks.fieldIdByClientId);
  if (record.formDraft !== undefined) useFormDrafts.getState().restore(docPath, record.formDraft);
}

function intervalMsFromStore(): number {
  const sec = useAppStore.getState().autosaveIntervalSec;
  const safe =
    typeof sec === "number" && Number.isFinite(sec) && sec > 0
      ? sec
      : DEFAULT_AUTOSAVE_INTERVAL_SEC;
  return safe * 1000;
}

/** Thin effect: at most every `autosaveIntervalSec` (default 10) while
 * dirty, and immediately on blur / hidden. Writes nothing when clean. */
export function useDocumentAutosave(docPath: string): void {
  const lastSavedAtRef = useRef<number | null>(null);

  useEffect(() => {
    lastSavedAtRef.current = null;
    let inFlight = false;

    async function write(force: boolean): Promise<void> {
      if (inFlight) return;
      const now = Date.now();
      const dirty = hasPendingFills(docPath);
      if (!autosaveScheduler(now, lastSavedAtRef.current, dirty, intervalMsFromStore(), force)) {
        return;
      }
      inFlight = true;
      try {
        // SQLite / IPC failure: try again on the next tick or blur.
        if (await putRecoveryRecord(docPath)) lastSavedAtRef.current = now;
      } finally {
        inFlight = false;
      }
    }

    const onBlur = () => {
      void write(true);
    };
    const onVisibility = () => {
      if (document.visibilityState === "hidden") void write(true);
    };

    const unsubAnn = useAnnotations.subscribe(() => {
      void write(false);
    });
    const unsubFilled = useFilledFields.subscribe(() => {
      void write(false);
    });
    const unsubDrafts = useFormDrafts.subscribe(() => {
      void write(false);
    });
    const intervalId = window.setInterval(() => {
      void write(false);
    }, 1000);
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onVisibility);
    void write(false);

    return () => {
      unsubAnn();
      unsubFilled();
      unsubDrafts();
      window.clearInterval(intervalId);
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [docPath]);
}
