import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SignatureRecord } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { ColorPicker } from "@/components/ui/color-picker";
import { pngBytes } from "@/lib/pngBytes";
import { commandErrorText } from "@/lib/saveError";
import {
  drawTextStamp,
  stampDate,
  TEXT_STAMP_SIDE,
  textStampName,
  type TextStamp,
} from "@/lib/textStamp";
import { useSignatureStore } from "@/stores/signatureStore";
import { useStampForm } from "@/stores/stampFormStore";

const PREVIEW_SIDE = 640;
/** A longer text would be too small to read on the page. */
const MAX_LINE = 60;
const PRESETS = [
  { nameKey: "stamp.presets.approved" },
  { nameKey: "stamp.presets.paid" },
  { nameKey: "stamp.presets.copy" },
  { nameKey: "stamp.presets.confidential" },
];

interface Props {
  onCreated: (stamp: SignatureRecord) => void;
}

/** "From text": the stamp is a picture of the lines, ready to be used again. */
export function TextStampForm({ onCreated }: Props) {
  const { t } = useTranslation("workspace");
  const { change, text, secondLine, hasDate, color, framed } = useStampForm();
  const createFromPngBytes = useSignatureStore((state) => state.createFromPngBytes);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const shownText = text ?? t(PRESETS[0].nameKey);
  const isEmpty = shownText.trim() === "";

  /** The date is the day of the call, also when the app runs over midnight. */
  function stampOfToday(): TextStamp {
    const date = hasDate ? stampDate(new Date()) : null;
    return { text: shownText, secondLine, date, color, framed };
  }

  async function create() {
    setBusy(true);
    setError(null);
    try {
      const stamp = stampOfToday();
      const canvas = document.createElement("canvas");
      await drawTextStamp(canvas, stamp, TEXT_STAMP_SIDE);
      const name = textStampName(stamp);
      const stored = await createFromPngBytes(await pngBytes(canvas), name, "stamp");
      if (stored.ok) onCreated(stored.picture);
      else setError(stored.error);
    } catch (cause) {
      setError(commandErrorText(cause));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      aria-labelledby="text-stamp-title"
      className="space-y-3"
      onSubmit={(event) => {
        event.preventDefault();
        void create();
      }}
    >
      <h3 id="text-stamp-title" className="text-xs font-medium">
        {t("stamp.from_text")}
      </h3>
      <div role="group" aria-label={t("stamp.presets.title")} className="flex flex-wrap gap-1">
        {PRESETS.map(({ nameKey }) => (
          <Button
            key={nameKey}
            type="button"
            variant="outline"
            onClick={() => change({ text: t(nameKey) })}
          >
            {t(nameKey)}
          </Button>
        ))}
      </div>
      <label className="block text-xs">
        {t("stamp.text")}
        <input
          value={shownText}
          maxLength={MAX_LINE}
          onChange={(event) => change({ text: event.target.value })}
          aria-invalid={isEmpty}
          aria-describedby={isEmpty ? "text-stamp-empty" : undefined}
          className="k-input w-full min-w-0"
        />
      </label>
      {isEmpty && (
        <p id="text-stamp-empty" className="text-xs text-[var(--color-text-muted)]">
          {t("stamp.text_empty")}
        </p>
      )}
      <label className="block text-xs">
        {t("stamp.second_line")}
        <input
          value={secondLine}
          maxLength={MAX_LINE}
          onChange={(event) => change({ secondLine: event.target.value })}
          className="k-input w-full min-w-0"
        />
      </label>
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-xs">
        <label className="flex items-center gap-2">
          <Checkbox
            checked={hasDate}
            onCheckedChange={(checked) => change({ hasDate: checked === true })}
          />
          {t("stamp.date")}
        </label>
        <label className="flex items-center gap-2">
          <Checkbox
            checked={framed}
            onCheckedChange={(checked) => change({ framed: checked === true })}
          />
          {t("stamp.frame")}
        </label>
        <ColorPicker
          value={color}
          onChange={(next) => change({ color: next })}
          label={t("stamp.color")}
          toolKey="stamp"
        />
      </div>
      {!isEmpty && <TextStampPreview stamp={stampOfToday()} />}
      <Button type="submit" className="w-full" disabled={isEmpty || busy}>
        {t("stamp.create")}
      </Button>
      {error !== null && (
        <p role="alert" className="text-xs text-pretty text-[var(--color-danger)]">
          {error}
        </p>
      )}
    </form>
  );
}

/** The stamp on white paper, as the page shows it. */
function TextStampPreview({ stamp }: { stamp: TextStamp }) {
  const { t } = useTranslation("workspace");
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const { text, secondLine, date, color, framed } = stamp;

  useEffect(() => {
    let isLast = true;
    const shown = { text, secondLine, date, color, framed };
    if (canvasRef.current !== null) {
      // "Create stamp" draws the same and says what went wrong.
      drawTextStamp(canvasRef.current, shown, PREVIEW_SIDE, () => isLast).catch(() => undefined);
    }
    return () => {
      isLast = false;
    };
  }, [text, secondLine, date, color, framed]);

  return (
    <div className="flex h-24 items-center justify-center rounded-md border border-[var(--color-border)] page-white p-2">
      <canvas
        ref={canvasRef}
        role="img"
        aria-label={t("stamp.preview", { name: textStampName(stamp) })}
        className="max-h-full max-w-full"
      />
    </div>
  );
}
