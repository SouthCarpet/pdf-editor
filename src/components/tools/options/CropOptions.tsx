// Delta U: reusable Crop options panel. The workspace CropPanel drives
// this through a drag-rect overlay; the pipeline node uses the same
// schema with text-driven inputs.
//
// Phase 17 Task 86a - extended surface:
//   aspect-ratio lock (Free / 1:1 / 4:3 / 16:9 / A4 / Letter / Custom)
//   preset crop sizes dropdown (A3/A4/A5/Letter/Legal/Tabloid/Custom)
//   margin presets + custom mm input
//   live W x H readout in selected unit (pt / mm / in)
//   "Apply to" radio: Current / All / Odd / Even / Range
//   auto-detect threshold slider under "Advanced ▾"
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Input } from "@/components/ui/input";
import { CheckField, RadioField, SelectField, SliderField, TextField } from "./fields";
import type {
  AspectRatio,
  CropApplyTo,
  CropOptionsValue,
  CropUnit,
  MarginPreset,
  PageSizePreset,
} from "./defaults";
export { DEFAULT_CROP_OPTIONS } from "./defaults";
export type { CropOptionsValue } from "./defaults";

interface Props {
  value: CropOptionsValue;
  onChange: (next: CropOptionsValue) => void;
  mode?: "standalone" | "pipeline-node";
}

const PT_PER_MM = 72 / 25.4;
const PT_PER_IN = 72;

function ptToUnit(pt: number, unit: CropUnit): string {
  if (unit === "mm") return (pt / PT_PER_MM).toFixed(1) + " mm";
  if (unit === "in") return (pt / PT_PER_IN).toFixed(2) + " in";
  return pt.toFixed(0) + " pt";
}

type Setter = <K extends keyof CropOptionsValue>(key: K, next: CropOptionsValue[K]) => void;

interface SectionProps {
  value: CropOptionsValue;
  set: Setter;
}

const APPLY_TO: CropApplyTo[] = ["current", "all", "odd", "even", "range"];

function AspectRatioSection({ value, set }: SectionProps) {
  const { t } = useTranslation("tools");
  return (
    <>
      <SelectField
        label={t("crop.aspect_lock")}
        value={value.aspect_ratio}
        onChange={(v) => set("aspect_ratio", v as AspectRatio)}
      >
        <option value="free">{t("crop.aspect_free")}</option>
        <option value="1:1">1:1</option>
        <option value="4:3">4:3</option>
        <option value="16:9">16:9</option>
        <option value="a4-portrait">{t("crop.size_a4_portrait")}</option>
        <option value="a4-landscape">{t("crop.size_a4_landscape")}</option>
        <option value="letter-portrait">{t("crop.letter_portrait")}</option>
        <option value="letter-landscape">{t("crop.letter_landscape")}</option>
        <option value="custom">{t("crop.aspect_custom")}</option>
      </SelectField>
      {value.aspect_ratio === "custom" && (
        <div className="grid grid-cols-2 gap-2">
          <Input
            type="number"
            min={1}
            value={value.aspect_ratio_w}
            onChange={(e) => set("aspect_ratio_w", Number(e.target.value) || 1)}
            placeholder="W"
            aria-label={t("crop.aspect_ratio_width")}
          />
          <Input
            type="number"
            min={1}
            value={value.aspect_ratio_h}
            onChange={(e) => set("aspect_ratio_h", Number(e.target.value) || 1)}
            placeholder="H"
            aria-label={t("crop.aspect_ratio_height")}
          />
        </div>
      )}
    </>
  );
}

function MarginSection({ value, set }: SectionProps) {
  const { t } = useTranslation("tools");
  return (
    <>
      <SelectField
        label={t("crop.margin_preset")}
        value={value.margin_preset}
        onChange={(v) => set("margin_preset", v as MarginPreset)}
      >
        <option value="none">{t("crop.margin_none")}</option>
        <option value="tight">{t("crop.margin_tight")}</option>
        <option value="standard">{t("crop.margin_standard")}</option>
        <option value="loose">{t("crop.margin_loose")}</option>
        <option value="custom">{t("crop.margin_custom")}</option>
      </SelectField>
      {value.margin_preset === "custom" && (
        <Input
          type="number"
          min={0}
          value={value.margin_custom_mm}
          onChange={(e) => set("margin_custom_mm", Number(e.target.value) || 0)}
          placeholder={t("crop.unit_mm")}
          aria-label={t("crop.margin_custom_aria")}
        />
      )}
    </>
  );
}

function ApplyToSection({ value, set }: SectionProps) {
  const { t } = useTranslation("tools");
  // Built at each draw, so a change of the language changes it at once.
  const labels: Record<CropApplyTo, string> = {
    current: t("crop.apply_current"),
    all: t("crop.apply_all"),
    odd: t("crop.apply_odd"),
    even: t("crop.apply_even"),
    range: t("crop.apply_range"),
  };
  return (
    <>
      <fieldset className="k-radio-group">
        <legend className="k-label">{t("crop.apply_to")}</legend>
        {APPLY_TO.map((val) => (
          <RadioField
            key={val}
            name="crop-apply-to"
            label={labels[val]}
            checked={value.apply_to === val}
            onChange={() => {
              set("apply_to", val);
              set("apply_to_all_pages", val === "all");
            }}
          />
        ))}
      </fieldset>
      {value.apply_to === "range" && (
        <Input
          type="text"
          value={value.apply_range}
          onChange={(e) => set("apply_range", e.target.value)}
          placeholder={t("crop.range_placeholder")}
          aria-label={t("crop.page_range_aria")}
        />
      )}
    </>
  );
}

function parseBbox(text: string): CropOptionsValue["bbox"] {
  const parts = text.split(",").map((s) => Number(s.trim()));
  if (parts.length === 4 && parts.every(Number.isFinite)) {
    return parts as [number, number, number, number];
  }
  return null;
}

function ManualBboxSection({ value, set }: SectionProps) {
  const { t } = useTranslation("tools");
  return (
    <TextField label={t("crop.manual_bbox")}>
      <Input
        type="text"
        value={value.bbox?.join(", ") ?? ""}
        onChange={(e) => set("bbox", parseBbox(e.target.value))}
        placeholder={t("crop.bbox_placeholder")}
        aria-label={t("crop.manual_bbox")}
      />
    </TextField>
  );
}

function AdvancedSection({ value, set }: SectionProps) {
  const { t } = useTranslation("tools");
  const [advanced, setAdvanced] = useState(false);
  return (
    <>
      <button
        type="button"
        onClick={() => setAdvanced((a) => !a)}
        className="k-btn k-btn-ghost k-btn-auto"
        aria-expanded={advanced}
        aria-label={t("crop.toggle_advanced")}
      >
        {advanced ? t("crop.hide_advanced") : t("crop.advanced")}
      </button>
      {advanced && (
        <SliderField
          label={t("crop.threshold")}
          value={value.auto_detect_threshold}
          min={0}
          max={255}
          onChange={(v) => set("auto_detect_threshold", v)}
        />
      )}
    </>
  );
}

export function CropOptions({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  const set: Setter = (key, next) => onChange({ ...value, [key]: next });
  const w = value.bbox?.[2] ?? 0;
  const h = value.bbox?.[3] ?? 0;

  return (
    <div className="space-y-4">
      <CheckField
        label={t("crop.auto_detect")}
        checked={value.auto_detect}
        onChange={(c) => set("auto_detect", c)}
      />

      <AspectRatioSection value={value} set={set} />

      <SelectField
        label={t("crop.preset_size")}
        value={value.page_size_preset}
        onChange={(v) => set("page_size_preset", v as PageSizePreset)}
      >
        <option value="custom">{t("crop.size_custom")}</option>
        <option value="a3">A3</option>
        <option value="a4">A4</option>
        <option value="a5">A5</option>
        <option value="letter">Letter</option>
        <option value="legal">Legal</option>
        <option value="tabloid">Tabloid</option>
      </SelectField>

      <MarginSection value={value} set={set} />

      <SelectField
        label={t("crop.unit")}
        value={value.unit}
        onChange={(v) => set("unit", v as CropUnit)}
      >
        <option value="pt">{t("crop.unit_points")}</option>
        <option value="mm">{t("crop.unit_millimetres")}</option>
        <option value="in">{t("crop.unit_inches")}</option>
      </SelectField>
      <p className="k-caption k-num">
        {t("crop.size_readout", { width: ptToUnit(w, value.unit), height: ptToUnit(h, value.unit) })}
      </p>

      <ApplyToSection value={value} set={set} />

      <TextField label={t("crop.page_index")}>
        <Input
          type="number"
          min={0}
          value={value.page_index}
          onChange={(e) => set("page_index", Number(e.target.value))}
          aria-label={t("crop.page_index")}
        />
      </TextField>

      {!value.auto_detect && <ManualBboxSection value={value} set={set} />}

      <AdvancedSection value={value} set={set} />
    </div>
  );
}
