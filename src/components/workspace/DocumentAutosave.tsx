// Plan 062 T4.3: workspace-side autosave host. Interval + blur live in
// `useDocumentAutosave`; this component also offers crash recovery with
// the same Dialog primitive as the close guard. Never auto-applies.
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import {
  deleteRecoveryRecord,
  deleteUnusedBaseCopy,
  hasPendingFills,
  restorePlan,
  type RestorePlan,
} from "@/lib/recoveryRecord";
import { timedSaveOf } from "@/lib/saveSnapshot";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { fileMtimeMs } from "@/tauri/bridge";
import { currentLocale } from "@/i18n/format";
import {
  parseAutosaveRecord,
  restoreAutosaveRecord,
  shouldOfferRecovery,
  useDocumentAutosave,
  type AutosaveRecord,
} from "./autosave";

function formatSavedAt(savedAt: number): string {
  return new Date(savedAt).toLocaleString(currentLocale());
}

interface Offer {
  record: AutosaveRecord;
  plan: RestorePlan;
}

/** The record of an earlier run of the app, when it holds work to restore.
 * A tab that has work of its own wrote the record itself. */
async function findOffer(path: string): Promise<Offer | null> {
  if (hasPendingFills(path) || timedSaveOf(path) !== undefined) return null;
  const result = await commands.autosaveGet(path);
  if (result.status !== "ok" || typeof result.data !== "string") return null;
  const record = parseAutosaveRecord(result.data);
  if (record === null || !shouldOfferRecovery(record, await fileMtimeMs(path))) return null;
  return { record, plan: await restorePlan(record) };
}

export function DocumentAutosave({ path }: { path: string }) {
  useDocumentAutosave(path);
  const { t } = useTranslation("workspace");
  const [offer, setOffer] = useState<Offer | null>(null);

  useEffect(() => {
    let cancelled = false;
    findOffer(path)
      .then((found) => {
        if (!cancelled) setOffer(found);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [path]);

  function onRestore() {
    if (offer === null) return;
    restoreAutosaveRecord(path, offer.record, offer.plan);
    setOffer(null);
  }

  function onDiscard() {
    const basePath = offer?.record.basePath;
    setOffer(null);
    void (basePath ? deleteUnusedBaseCopy(path, basePath) : deleteRecoveryRecord(path));
  }

  const time = offer ? formatSavedAt(offer.record.savedAt) : "";
  const isBlocked = offer?.plan.kind === "blocked";

  return (
    <Dialog
      open={offer !== null}
      onOpenChange={(isOpen) => {
        if (!isOpen) setOffer(null);
      }}
    >
      <DialogContent closeLabel={t("common:close")}>
        <DialogHeader>
          <DialogTitle>{t("autosave.title", { time })}</DialogTitle>
          <DialogDescription>
            {isBlocked ? t("autosave.blocked") : t("autosave.description")}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={onDiscard}>
            {t("autosave.discard")}
          </Button>
          {isBlocked ? (
            <Button onClick={() => setOffer(null)}>{t("common:close")}</Button>
          ) : (
            <Button onClick={onRestore}>{t("autosave.restore")}</Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
