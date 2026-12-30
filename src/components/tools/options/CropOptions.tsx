// The options of the crop step of the Pipeline. The Crop panel of a document
// draws the box on the page instead.
import { useTranslation } from "react-i18next";
import { CheckField, SliderField } from "./fields";
import { PagesField } from "./PagesField";
import { PageNumberField, TypedField } from "./TypedField";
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

function readBbox(text: string): CropOptionsValue["bbox"] | undefined {
  if (text.trim() === "") return null;
  const parts = text.split(",").map((part) => (part.trim() === "" ? NaN : Number(part)));
  const isBox = parts.length === 4 && parts.every(Number.isFinite);
  return isBox ? (parts as [number, number, number, number]) : undefined;
}

function ManualBboxSection({ value, set }: SectionProps) {
  const { t } = useTranslation("tools");
  return (
    <TypedField
      label={t("crop.manual_bbox")}
      value={value.bbox}
      write={(bbox) => bbox?.join(", ") ?? ""}
      read={readBbox}
      whenWrong={null}
      problem={t("crop.bbox_wrong")}
      placeholder={t("crop.bbox_placeholder")}
      onChange={(bbox) => set("bbox", bbox)}
    />
  );
}

/** The page counts only for the automatic box. */
function AutomaticSection({ value, set }: SectionProps) {
  const { t } = useTranslation("tools");
  return (
    <>
      <SliderField
        label={t("crop.threshold")}
        value={value.auto_detect_threshold}
        min={0}
        max={255}
        onChange={(v) => set("auto_detect_threshold", v)}
      />
      <PageNumberField
        label={t("crop.page_index")}
        index={value.page_index}
        problem={t("pages.wrong_number")}
        onChange={(index) => set("page_index", index)}
      />
    </>
  );
}

export function CropOptions({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  const set: SectionProps["set"] = (key, next) => onChange({ ...value, [key]: next });
  const Section = value.auto_detect ? AutomaticSection : ManualBboxSection;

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
    </div>
  );
}
