import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { parsePageRanges } from "../tools/extractSelection";

export interface ImportFile {
  path: string;
  name: string;
  pageCount: number;
}

interface Props {
  file: ImportFile;
  onInsert: (pages: number[]) => void;
  onCancel: () => void;
}

/** Asks which pages of the picked file go into the document. */
export function InsertFromPdf({ file, onInsert, onCancel }: Props) {
  const { t } = useTranslation(["tools", "common"]);
  const [ranges, setRanges] = useState(file.pageCount > 1 ? `1-${file.pageCount}` : "1");
  const pages = [...parsePageRanges(ranges, file.pageCount)].sort((a, b) => a - b);

  function submit(event: FormEvent) {
    event.preventDefault();
    if (pages.length > 0) onInsert(pages);
  }

  return (
    <form
      onSubmit={submit}
      className="flex shrink-0 flex-wrap items-center gap-2 border-b border-[var(--color-border)] bg-[var(--color-background)] px-3 py-1.5 text-[length:var(--text-sm)]"
    >
      <label className="flex min-w-0 items-center gap-2">
        <span className="max-w-96 truncate" title={file.path}>
          {t("organize.range_of", { name: file.name, count: file.pageCount })}
        </span>
        <input
          autoFocus
          className="k-input w-32 tabular-nums"
          value={ranges}
          placeholder={t("organize.range_placeholder")}
          onChange={(event) => setRanges(event.target.value)}
        />
      </label>
      <Button type="submit" disabled={pages.length === 0}>
        {t("organize.insert_pages", { count: pages.length })}
      </Button>
      <Button variant="ghost" onClick={onCancel} type="button">
        {t("common:cancel")}
      </Button>
      <span className="text-[var(--color-text-muted)]">{t("organize.insert_place")}</span>
    </form>
  );
}
