// Phase 17 Task 87 - Last session restore prompt.
//
// On mount, list the persisted SessionSlot rows. If any exist, surface
// a small banner with Restore / Discard. Restore opens the saved document
// as each other PDF opens; Discard wipes the table.
//
// v1 supports a single slot (slot = 0). Multi-tab restore is a
// follow-up that fans this banner into a slot picker.
import { useEffect, useState } from "react";
import { Info } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { useOpenFiles } from "@/components/opening/openFilesContext";
import { commands, type SessionSlot } from "@/bindings";

export function SessionRestorePrompt() {
  const { t } = useTranslation("common");
  const [slots, setSlots] = useState<SessionSlot[]>([]);
  const [dismissed, setDismissed] = useState(false);
  const { openPaths } = useOpenFiles();

  useEffect(() => {
    commands
      .sessionList()
      .then((r) => {
        if (r.status === "ok" && r.data.length > 0) setSlots(r.data);
      })
      .catch(() => {
        // Silent: the prompt is a convenience, not a critical path.
      });
  }, []);

  if (dismissed || slots.length === 0) return null;

  async function restore() {
    setDismissed(true);
    await openPaths([slots[0].doc_path]);
  }

  async function discard() {
    setDismissed(true);
    await commands.sessionClear().catch(() => {});
  }

  return (
    <div role="alert" className="k-alert k-alert--info mx-4 mt-2">
      <Info className="k-alert-icon h-4 w-4" aria-hidden="true" />
      <p className="k-alert-body">
        {t("session.restore_prompt", { count: slots.length })}
      </p>
      <div className="flex gap-2">
        <Button size="sm" variant="default" onClick={restore}>
          {t("session.restore")}
        </Button>
        <Button size="sm" variant="outline" onClick={discard}>
          {t("session.discard")}
        </Button>
      </div>
    </div>
  );
}