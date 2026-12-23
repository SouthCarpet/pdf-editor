import { useTranslation } from "react-i18next";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  formatKeys,
  groupTitle,
  SHORTCUT_GROUP_ORDER,
  shortcutTranslationKey,
} from "./shortcutDisplay";
import type { ShortcutBinding } from "./shortcuts";
import { listedRows, useShortcutTable } from "@/lib/shortcutRegistry";

/** The keys of one row as chips; "+" and "/" stay plain separators. */
function KeyChips({ row }: { row: ShortcutBinding }) {
  const { t } = useTranslation("workspace");
  const tokens = formatKeys(row);
  if (tokens.length === 0) {
    return <span className="text-xs text-[var(--color-text-muted)]">{t("shortcuts.no_key")}</span>;
  }
  return (
    <span className="flex shrink-0 items-center gap-1" aria-hidden="true">
      {tokens.map((token, index) =>
        token === "+" || token === "/" ? (
          <span key={`${token}-${index}`} className="text-xs text-[var(--color-text-muted)]">
            {token}
          </span>
        ) : (
          <kbd
            key={`${token}-${index}`}
            className="min-w-6 rounded-sm border border-[var(--color-border)] bg-[var(--color-surface-raised)] px-1.5 py-0.5 text-center text-xs font-medium text-[var(--color-text)]"
          >
            {token === "," ? t("shortcuts.comma") : token}
          </kbd>
        ),
      )}
    </span>
  );
}

interface ShortcutOverlayProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function ShortcutOverlay({ open, onOpenChange }: ShortcutOverlayProps) {
  const { t } = useTranslation(["workspace", "common"]);
  const listed = listedRows(useShortcutTable());

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        closeLabel={t("common:close")}
        className="max-h-[85vh] max-w-3xl overflow-y-auto rounded-lg"
      >
        <DialogHeader>
          <DialogTitle className="text-balance">{t("workspace:shortcuts.title")}</DialogTitle>
          <DialogDescription className="text-pretty">
            {t("workspace:shortcuts.description")}
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-x-8 gap-y-6 sm:grid-cols-2">
          {SHORTCUT_GROUP_ORDER.map((group) => {
            const rows = listed.filter((row) => row.group === group);
            if (rows.length === 0) return null;
            return (
              <section key={group} aria-labelledby={`shortcut-group-${group}`}>
                <h3
                  id={`shortcut-group-${group}`}
                  className="mb-2 text-sm font-semibold text-[var(--color-text)]"
                >
                  {groupTitle(t, group)}
                </h3>
                <div className="divide-y divide-[var(--color-border)]">
                  {rows.map((row, rowIndex) => (
                    <div
                      key={`${row.id}-${rowIndex}`}
                      data-shortcut-id={row.id}
                      className="flex min-h-[var(--control-h)] items-center justify-between gap-4 py-2 text-sm"
                    >
                      <span className="text-pretty text-[var(--color-text)]">
                        {t(shortcutTranslationKey(row))}
                      </span>
                      <KeyChips row={row} />
                    </div>
                  ))}
                </div>
              </section>
            );
          })}
        </div>
      </DialogContent>
    </Dialog>
  );
}
