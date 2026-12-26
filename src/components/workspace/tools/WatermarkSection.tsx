import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SignatureRecord } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { SliderRow } from "@/components/ui/slider-row";
import { saveFailureText } from "@/lib/documentSave";
import { parsePageList } from "@/lib/parsePageList";
import { putWatermark } from "@/lib/watermark";

const FIRST_OPACITY = 25;
/** Of the page width. */
const WIDTH = 0.8;

interface Props {
  docId: string;
  pageCount: number;
  /** The stamp that the user chose in the list. */
  stamp: SignatureRecord | null;
}

/** Puts the chosen stamp on all pages of the document, or on some of them. */
export function WatermarkSection({ docId, pageCount, stamp }: Props) {
  const { t } = useTranslation("workspace");
  const hintId = useId();
  const [opacity, setOpacity] = useState(FIRST_OPACITY);
  const [isDiagonal, setIsDiagonal] = useState(true);
  const [pageText, setPageText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const isEveryPage = pageText.trim() === "";
  const pages = isEveryPage ? null : parsePageList(pageText, pageCount);
  const isWrongRange = !isEveryPage && pages === null;

  async function put(picture: string) {
    setBusy(true);
    setError(null);
    try {
      const place = { spot: "middle", width: WIDTH, angle: isDiagonal ? 45 : 0 } as const;
      const result = await putWatermark(docId, { picture, place, pages, opacity: opacity / 100 });
      if (result.outcome === "failed") setError(saveFailureText(result.error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      aria-label={t("stamp.watermark.title")}
      className="space-y-3"
      onSubmit={(event) => {
        event.preventDefault();
        if (stamp !== null) void put(stamp.file_path);
      }}
    >
      <SliderRow
        label={t("stamp.watermark.opacity")}
        value={opacity}
        min={5}
        max={100}
        step={5}
        display={`${opacity}%`}
        onChange={setOpacity}
      />
      <label className="flex items-center gap-2 text-xs">
        <Checkbox
          checked={isDiagonal}
          onCheckedChange={(checked) => setIsDiagonal(checked === true)}
        />
        {t("stamp.watermark.diagonal")}
      </label>
      <label className="block text-xs">
        {t("stamp.watermark.pages")}
        <Input
          value={pageText}
          onChange={(event) => setPageText(event.target.value)}
          aria-invalid={isWrongRange}
          aria-describedby={hintId}
        />
      </label>
      <p
        id={hintId}
        className={
          isWrongRange
            ? "text-xs text-pretty text-[var(--color-danger)]"
            : "text-xs text-pretty text-[var(--color-text-muted)]"
        }
      >
        {isWrongRange
          ? t("stamp.watermark.wrong_pages", { last: pageCount })
          : t("stamp.watermark.pages_hint")}
      </p>
      <Button type="submit" className="w-full" disabled={stamp === null || isWrongRange || busy}>
        {t(busy ? "stamp.watermark.busy" : "stamp.watermark.put")}
      </Button>
      {stamp === null && (
        <p className="text-xs text-pretty text-[var(--color-text-muted)]">
          {t("stamp.watermark.choose")}
        </p>
      )}
      {error !== null && (
        <p role="alert" className="text-xs text-pretty text-[var(--color-danger)]">
          {error}
        </p>
      )}
    </form>
  );
}
