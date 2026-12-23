import { useTranslation } from "react-i18next";
import {
  formatKeys,
  groupTitle,
  SHORTCUT_GROUP_ORDER,
  shortcutTranslationKey,
} from "@/components/workspace/shortcutDisplay";
import { listedRows, useKeyText, useShortcutTable } from "@/lib/shortcutRegistry";

/** The shortcut sheet as plain text for the help panel: the two app keys
 * first, then the groups, all from the one table with the user's keys. */
export function ShortcutList() {
  const { t } = useTranslation(["workspace", "common"]);
  const rows = listedRows(useShortcutTable());
  const keyText = useKeyText();
  const comma = t("workspace:shortcuts.comma");
  const keys = (row: (typeof rows)[number]) =>
    formatKeys(row).map((token) => (token === "," ? comma : token)).join(" ") ||
    t("workspace:shortcuts.no_key");
  return (
    <div className="space-y-4">
      <p>
        {t("common:shell.help.app_keys", {
          help: keyText("open-help"),
          settings: keyText("open-settings"),
        })}
      </p>
      {SHORTCUT_GROUP_ORDER.filter((group) => rows.some((row) => row.group === group)).map((group) => (
        <section key={group} aria-label={groupTitle(t, group)}>
          <h3 className="mb-1 font-semibold text-[var(--color-text)]">{groupTitle(t, group)}</h3>
          <dl>
            {rows.filter((row) => row.group === group).map((row, index) => (
              <div key={`${row.id}-${index}`} className="flex justify-between gap-4 py-1">
                <dt>{t(shortcutTranslationKey(row))}</dt>
                <dd className="k-num shrink-0 text-[var(--color-text)]">{keys(row)}</dd>
              </div>
            ))}
          </dl>
        </section>
      ))}
    </div>
  );
}
