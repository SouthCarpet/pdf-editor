// The result of Compare > Text: the words that only one document has, page by
// page, or why there is nothing to compare.
import { useState } from "react";
import { Minus, Plus } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { TextDiffChange, TextDiffResult, TextSide } from "@/bindings";
import { AlertNote } from "@/components/tools/options/fields";
import { Button } from "@/components/ui/button";

/** Two unlike documents of 300 pages have thousands of changes. */
const PAGES_AT_ONCE = 25;

function Change({ change }: { change: TextDiffChange }) {
  const { t } = useTranslation("workspace");
  const removed = change.kind === "removed";
  const Icon = removed ? Minus : Plus;
  return (
    <li className="flex items-start gap-1.5">
      <Icon
        className="mt-0.5 size-3.5 shrink-0"
        role="img"
        aria-label={removed ? t("compare.text_removed") : t("compare.text_added")}
      />
      <span
        className={
          removed
            ? "min-w-0 break-words bg-[var(--color-danger-soft)] px-1 text-[var(--color-text)] line-through"
            : "min-w-0 break-words bg-[var(--color-success-soft)] px-1 text-[var(--color-text)]"
        }
      >
        {change.text}
      </span>
    </li>
  );
}

/** Says what of one document was not compared. */
function SideNote({ side, document }: { side: TextSide; document: string }) {
  const { t } = useTranslation("workspace");
  if (!side.has_text) {
    return <AlertNote kind="warning">{t("compare.no_text", { document })}</AlertNote>;
  }
  if (side.picture_pages.length === 0) return null;
  return (
    <AlertNote kind="warning">
      {t("compare.picture_pages", {
        document,
        count: side.picture_pages.length,
        pages: side.picture_pages.join(", "),
      })}
    </AlertNote>
  );
}

export function TextDifferences({ result }: { result: TextDiffResult }) {
  const { t } = useTranslation("workspace");
  const [shown, setShown] = useState(PAGES_AT_ONCE);
  const compared = result.left.has_text && result.right.has_text;
  const rest = result.pages.length - shown;
  return (
    <div className="space-y-3 border-t border-[var(--color-border)] pt-4 text-xs">
      <h3 className="font-medium">{t("compare.text_differences")}</h3>
      <SideNote side={result.left} document={t("compare.left_document")} />
      <SideNote side={result.right} document={t("compare.right_document")} />
      {compared && result.pages.length === 0 && (
        <p className="text-pretty text-[var(--color-text-muted)]">
          {t("compare.no_text_differences")}
        </p>
      )}
      {result.pages.slice(0, shown).map((page) => (
        <section key={page.page} className="space-y-1">
          <h4 className="font-medium tabular-nums">{t("compare.text_page", { page: page.page })}</h4>
          <ul className="space-y-1">
            {page.changes.map((change, index) => (
              <Change key={index} change={change} />
            ))}
          </ul>
        </section>
      ))}
      {rest > 0 && (
        <Button variant="outline" className="w-full" onClick={() => setShown(shown + PAGES_AT_ONCE)}>
          {t("compare.text_more", { count: rest })}
        </Button>
      )}
    </div>
  );
}
