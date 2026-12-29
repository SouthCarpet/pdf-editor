// The options of the crop step of the Pipeline. The Crop panel of a document
// draws the box on the page instead.
import { useTranslation } from "react-i18next";
import { Input } from "@/components/ui/input";
import { CheckField, SliderField, TextField } from "./fields";
import { PagesField } from "./PagesField";
import type { CropOptionsValue } from "./defaults";
export { DEFAULT_CROP_OPTIONS } from "./defaults";
export type { CropOptionsValue } from "./defaults";

interface Props {
  value: CropOptionsValue;
  onChange: (next: CropOptionsValue) => void;
}

interface SectionProps {
  value: CropOptionsValue;
  set: <K extends keyof CropOptionsValue>(key: K, next: CropOptionsValue[K]) => void;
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

function ThresholdSection({ value, set }: SectionProps) {
  const { t } = useTranslation("tools");
  return (
    <SliderField
      label={t("crop.threshold")}
      value={value.auto_detect_threshold}
      min={0}
      max={255}
      onChange={(v) => set("auto_detect_threshold", v)}
    />
  );
}

export function CropOptions({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  const set: SectionProps["set"] = (key, next) => onChange({ ...value, [key]: next });
  const Section = value.auto_detect ? ThresholdSection : ManualBboxSection;

  return (
    <div className="space-y-4">
      <CheckField
        label={t("crop.auto_detect")}
        checked={value.auto_detect}
        onChange={(c) => set("auto_detect", c)}
      />
      <Section value={value} set={set} />
      <PagesField
        label={t("crop.apply_to")}
        value={value.pages}
        onChange={(pages) => set("pages", pages)}
        oddEven
      />
      <TextField label={t("crop.page_index")}>
        <Input
          type="number"
          min={0}
          value={value.page_index}
          onChange={(e) => set("page_index", Number(e.target.value))}
          aria-label={t("crop.page_index")}
        />
      </TextField>
    </div>
  );
}
