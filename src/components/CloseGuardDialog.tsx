// Plan 050 task D2-UX-2 (R2/R3), plan 177 A1 (spec 6.8, R14): ask before
// losing unsaved work.
//
// One dialog serves three reasons (`useCloseGuard().request`):
//   - "window": the close-request listener registered here
//     (`src/tauri/windowClose.ts` - JS-side only, no Rust change needed)
//   - "tab": `DocumentTabs` asks before it closes a tab
//   - "update": `updateStore` asks before the update download and start
// The title says why the dialog opened, and the body lists the unsaved
// documents, one per line.
//
// Close flow: the listener vetoes a close only while something is
// unsaved. After "Save and continue" or "Continue without saving" the state
// is clean, the listener asks the window to close again, and that second
// attempt goes through.
//
// "Save and continue" runs the existing annotations save flow
// (`pickSavePath` + `apply_annotations_cmd`, the same one
// `EditAnnotationsPanel` and `DetectFieldsSection` already use) for every
// affected document, then proceeds. Plan 119 p1c: the same flow writes
// typed AcroForm values. "Continue without saving" clears the tracked
// unsaved state (annotations, filled marks and typed form values) and
// proceeds. It writes nothing: plan 177 A3 P4, the file then keeps what the
// last timed save put into it, and the dialog says so with the time.
// "Cancel" just closes the dialog - nothing else changes.
//
// Both ways out of the document first stop its run of OCR (plan 177 A4). The
// run holds the save queue, and it has no use after the document closes.
import { useEffect, useState } from "react";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { onWindowCloseRequested, requestWindowClose } from "@/tauri/windowClose";
import { currentLocale } from "@/i18n/format";
import { useDocuments, type DocId, type OpenDocument } from "@/stores/documentStore";
import { useCloseGuard, type CloseReason } from "@/stores/closeGuardStore";
import { clearPendingWork } from "@/stores/pendingWork";
import { hasUnsavedWork, unsavedDocIds } from "@/lib/unsavedWork";
import { cancelDocumentOcr } from "@/lib/documentOcr";
import { saveDocument, toastSaveFailure } from "@/lib/documentSave";
import { deleteRecoveryRecord } from "@/lib/recoveryRecord";

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** One literal key per reason, so the i18n check sees every key. */
const TITLE: Record<CloseReason, (t: TFunction<"workspace">) => string> = {
  tab: (t) => t("common:close_dialog.title_tab"),
  window: (t) => t("common:close_dialog.title_window"),
  update: (t) => t("common:close_dialog.title_update"),
};

async function discardDocument(docId: DocId): Promise<void> {
  clearPendingWork(docId);
  useDocuments.getState().dropTimedSave(docId);
  useDocuments.getState().markDirty(docId, false);
  // Plan 062 T4.3 R3: drop the autosave row so the next open does not
  // re-offer work the user just discarded ("Neukladať"). Await the
  // delete before the document closes; a fire-and-forget would lose the
  // IPC on window teardown. After the stores: their change can write the row
  // one more time.
  await deleteRecoveryRecord(docId);
}

/** One unsaved document. Its file already holds the last timed save. */
function UnsavedDocument({ id, doc }: { id: DocId; doc: OpenDocument | undefined }) {
  const { t } = useTranslation("common");
  const savedAt = doc?.timedSave?.savedAt ?? null;
  return (
    <li>
      <span className="break-all">{fileName(doc?.path ?? id)}</span>
      {savedAt === null ? null : (
        <span className="k-caption block">
          {t("close_dialog.timed_save", { time: savedAtText(savedAt) })}
        </span>
      )}
    </li>
  );
}

function savedAtText(savedAt: number): string {
  return new Intl.DateTimeFormat(currentLocale(), {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(savedAt);
}

export function CloseGuardDialog() {
  const { t } = useTranslation("workspace");
  const pending = useCloseGuard((s) => s.pending);
  const request = useCloseGuard((s) => s.request);
  const dismiss = useCloseGuard((s) => s.dismiss);
  const documents = useDocuments((s) => s.documents);
  const [busy, setBusy] = useState(false);
  const [hint, setHint] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    onWindowCloseRequested(() => {
      const dirty = unsavedDocIds();
      if (dirty.length === 0) return false;
      void request("window", dirty).then((answer) => {
        if (answer === "proceed") void requestWindowClose();
      });
      return true;
    })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => {
        // No Tauri event channel: a browser-only `vite preview`, or a test
        // that does not mock this module. The guard simply does not
        // intercept close there.
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [request]);

  if (!pending) return null;

  const { docIds } = pending;
  const finish = () => pending.answer("proceed");

  async function onSave() {
    setBusy(true);
    setHint(false);
    docIds.forEach(cancelDocumentOcr);
    try {
      for (const id of docIds) {
        const result = await saveDocument(id);
        toastSaveFailure(result, id);
        if (result.outcome === "cancelled" || result.outcome === "failed") return;
        if (result.outcome === "nothing-to-save") {
          setHint(true);
          return;
        }
        // "saved": saveDocument wrote the pending annotations, but a
        // document can carry a separate Edit Text draft (`dirty`) that
        // this save does not touch. Re-check before trusting the loop is
        // done, so that unsaved work never closes silently.
        if (hasUnsavedWork(id)) {
          setHint(true);
          return;
        }
        // The save started this delete and did not wait for it. The app must
        // not end before it: the exit keeps a base copy that a record names.
        await deleteRecoveryRecord(id);
      }
      finish();
    } finally {
      setBusy(false);
    }
  }

  async function onDiscard() {
    setHint(false);
    setBusy(true);
    docIds.forEach(cancelDocumentOcr);
    try {
      for (const id of docIds) await discardDocument(id);
      finish();
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog
      open
      onOpenChange={(isOpen) => {
        if (!isOpen) dismiss();
      }}
    >
      <DialogContent closeLabel={t("common:close")}>
        <DialogHeader>
          <DialogTitle>{TITLE[pending.reason](t)}</DialogTitle>
          <DialogDescription>{t("common:close_dialog.body")}</DialogDescription>
          <ul className="space-y-0.5 text-sm">
            {docIds.map((id) => (
              <UnsavedDocument key={id} id={id} doc={documents.get(id)} />
            ))}
          </ul>
        </DialogHeader>
        {hint ? (
          <p className="k-caption">{t("close_guard.text_draft_hint")}</p>
        ) : null}
        <DialogFooter>
          <Button variant="ghost" onClick={dismiss} disabled={busy}>
            {t("common:cancel")}
          </Button>
          <Button
            variant="outline"
            className="enabled:border-[var(--color-danger)] enabled:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)]"
            onClick={() => void onDiscard()}
            disabled={busy}
          >
            {t("common:close_dialog.discard")}
          </Button>
          <Button onClick={() => void onSave()} disabled={busy}>
            {busy ? t("close_guard.saving") : t("common:close_dialog.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
