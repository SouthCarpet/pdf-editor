// The colour picker of the annotation tools: a swatch button that opens the
// wheel, the brightness, the HEX field and the last colours of the tool. A
// fill or a background also has "no fill" and an opacity (`allowTransparent`).
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ColorWheel } from "@/components/ui/color-wheel";
import { DraftInput } from "@/components/ui/draft-input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { hexToHsv, hsvToHex, parseHex, type Hsv } from "@/lib/color";
import { beginGesture } from "@/lib/gesture";
import { pushRecentColor, quickColors } from "@/lib/recentColors";
import { cn } from "@/lib/utils";

const NO_FILL = "transparent";
const NO_FILL_PATTERN = "repeating-conic-gradient(#ccc 0 25%, #fff 0 50%) 0/8px 8px";

interface ColorPickerProps {
  /** `#rrggbb`, `#rrggbbaa` or `transparent`. */
  value: string;
  onChange: (next: string) => void;
  allowTransparent?: boolean;
  label: string;
  /** The tool that the last colours belong to. */
  toolKey: string;
  className?: string;
}

export function ColorPicker({ label, className, ...panel }: ColorPickerProps) {
  const { t } = useTranslation("common");
  const { value } = panel;
  return (
    <div className={cn("flex items-center gap-2", className)}>
      <span className="text-xs text-[var(--color-text-muted)]">{label}</span>
      <Popover>
        <PopoverTrigger asChild>
          <button
            type="button"
            className="h-8 w-10 shrink-0 cursor-pointer rounded-[var(--radius-md)] border border-[var(--color-control)]"
            style={{ background: value === NO_FILL ? NO_FILL_PATTERN : value }}
            aria-label={t("color_picker.pick", { label })}
          />
        </PopoverTrigger>
        <PopoverContent
          className="k-color w-60 overflow-y-auto"
          style={{ maxHeight: "var(--radix-popover-content-available-height)" }}
          collisionPadding={8}
          aria-label={label}
          // The HEX field gives its text when the focus leaves it, and the
          // panel closes before the browser moves the focus.
          onPointerDownOutside={() => (document.activeElement as HTMLElement | null)?.blur()}
        >
          <ColorPanel {...panel} />
        </PopoverContent>
      </Popover>
    </div>
  );
}

/** The colour of the value and its opacity. "No fill" starts at white. */
function partsOf(value: string): { rgb: string; alpha: number } {
  if (value === NO_FILL) return { rgb: "#ffffff", alpha: 1 };
  const alpha = value.length === 9 ? parseInt(value.slice(7), 16) / 255 : 1;
  return { rgb: value.slice(0, 7).toLowerCase(), alpha };
}

function withAlpha(rgb: string, alpha: number): string {
  if (alpha >= 1) return rgb;
  return rgb + Math.round(alpha * 255).toString(16).padStart(2, "0");
}

/** The wheel keeps its place when the value has no hue: grey and black. */
function shownHsv(kept: Hsv, rgb: string): Hsv {
  if (hsvToHex(kept) === rgb) return kept;
  const next = hexToHsv(rgb);
  return next.s === 0 ? { ...next, h: kept.h } : next;
}

/** Keeps the last colour of an open panel for the next time it opens. */
function useRecentColor(toolKey: string, value: string) {
  const last = useRef(value);
  useEffect(() => {
    last.current = value;
  }, [value]);
  useEffect(() => {
    const first = last.current;
    return () => {
      if (last.current !== first) pushRecentColor(toolKey, last.current);
    };
  }, [toolKey]);
}

function ColorPanel({ value, onChange, allowTransparent = false, toolKey }: Omit<ColorPickerProps, "label" | "className">) {
  const { t } = useTranslation("common");
  const { rgb, alpha } = partsOf(value);
  const [kept, setKept] = useState<Hsv>(() => hexToHsv(rgb));
  const [quick] = useState(() => quickColors(toolKey));
  const hsv = shownHsv(kept, rgb);
  useRecentColor(toolKey, value);

  function change(next: Hsv) {
    setKept(next);
    onChange(withAlpha(hsvToHex(next), alpha));
  }

  return (
    <>
      {/* A colour of the wheel on black would stay black. */}
      <ColorWheel hsv={hsv} onChange={(picked) => change({ ...picked, v: hsv.v === 0 ? 1 : hsv.v })} />
      <PercentSlider
        label={t("color_picker.brightness")}
        value={hsv.v}
        onChange={(v) => change({ ...hsv, v })}
      />
      {allowTransparent && (
        <PercentSlider
          label={t("color_picker.opacity")}
          value={value === NO_FILL ? 0 : alpha}
          onChange={(next) => onChange(withAlpha(rgb, next))}
        />
      )}
      <div className="flex items-center gap-2">
        <span
          aria-hidden="true"
          className="h-8 w-8 shrink-0 rounded-[var(--radius-sm)] border border-[var(--color-control)]"
          style={{ background: value === NO_FILL ? NO_FILL_PATTERN : value }}
        />
        <DraftInput
          aria-label={t("color_picker.hex")}
          value={rgb}
          onCommit={(text) => {
            const typed = parseHex(text);
            if (typed !== null && (typed !== rgb || value === NO_FILL)) onChange(withAlpha(typed, alpha));
          }}
          className="k-input min-w-0 flex-1"
        />
      </div>
      <div className="flex flex-wrap gap-1">
        {quick.map((color) => (
          <button
            key={color}
            type="button"
            onClick={() => onChange(color)}
            className="h-6 w-6 cursor-pointer rounded-[var(--radius-sm)] border border-[var(--color-control)] aria-pressed:outline-2 aria-pressed:outline-[var(--color-text)]"
            style={{ background: color }}
            aria-pressed={color === value}
            aria-label={t("color_picker.use", { color })}
          />
        ))}
      </div>
      {allowTransparent && (
        <button type="button" onClick={() => onChange(NO_FILL)} className="k-btn k-btn-secondary">
          {t("color_picker.no_fill")}
        </button>
      )}
    </>
  );
}

function PercentSlider({ label, value, onChange }: { label: string; value: number; onChange: (next: number) => void }) {
  const percent = Math.round(value * 100);
  return (
    <label className="block text-xs text-[var(--color-text-muted)]">
      <span className="flex justify-between">
        <span>{label}</span>
        <span className="tabular-nums">{percent} %</span>
      </span>
      <input
        type="range"
        min={0}
        max={100}
        value={percent}
        aria-label={label}
        aria-valuetext={`${percent} %`}
        className="k-slider"
        style={{ "--k-fill": `${percent}%` } as React.CSSProperties}
        onPointerDown={beginGesture}
        onChange={(event) => onChange(Number(event.target.value) / 100)}
      />
    </label>
  );
}
