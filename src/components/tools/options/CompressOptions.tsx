// The options of Compress, for the tool page and for the step of the Pipeline.
import { useTranslation } from "react-i18next";
import type { CompressionPreset } from "@/bindings";
import { SelectField, SliderField } from "./fields";
import type { CompressOptionsValue } from "./defaults";
export { DEFAULT_COMPRESS_OPTIONS } from "./defaults";
export type { CompressOptionsValue } from "./defaults";

interface Props {
  value: CompressOptionsValue;
  onChange: (next: CompressOptionsValue) => void;
}

export function CompressOptions({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  const set = <K extends keyof CompressOptionsValue>(key: K, next: CompressOptionsValue[K]) =>
    onChange({ ...value, [key]: next });
  return (
    <div className="space-y-4">
      <SelectField
        label={t("compress.preset")}
        value={value.preset}
        onChange={(v) => set("preset", v as CompressionPreset)}
      >
        <option value="recommended">{t("compress.preset_recommended")}</option>
        <option value="high">{t("compress.preset_high")}</option>
        <option value="maximum">{t("compress.preset_maximum")}</option>
        <option value="custom">{t("compress.preset_custom")}</option>
      </SelectField>
      {value.preset === "custom" && (
        <>
          <SliderField
            label={t("compress.quality")}
            value={value.quality}
            min={1}
            max={100}
            onChange={(v) => set("quality", v)}
          />
          <SliderField
            label={t("compress.resolution")}
            value={value.dpi}
            min={36}
            max={300}
            unit="dpi"
            onChange={(v) => set("dpi", v)}
          />
          <SelectField
            label={t("compress.colours")}
            value={value.grey ? "grey" : "keep"}
            onChange={(v) => set("grey", v === "grey")}
          >
            <option value="keep">{t("compress.colours_keep")}</option>
            <option value="grey">{t("compress.colours_grey")}</option>
          </SelectField>
        </>
      )}
    </div>
  );
}
