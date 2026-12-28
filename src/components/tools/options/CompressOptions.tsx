// The options of Compress, for the tool page and for the step of the Pipeline.
import { useTranslation } from "react-i18next";
import type { CompressionPreset } from "@/bindings";
import { SelectField } from "./fields";
import type { CompressOptionsValue } from "./defaults";
export { DEFAULT_COMPRESS_OPTIONS } from "./defaults";
export type { CompressOptionsValue } from "./defaults";

interface Props {
  value: CompressOptionsValue;
  onChange: (next: CompressOptionsValue) => void;
}

export function CompressOptions({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  return (
    <div className="space-y-4">
      <SelectField
        label={t("compress.preset")}
        value={value.preset}
        onChange={(v) => onChange({ ...value, preset: v as CompressionPreset })}
      >
        <option value="recommended">{t("compress.preset_recommended")}</option>
        <option value="high">{t("compress.preset_high")}</option>
        <option value="maximum">{t("compress.preset_maximum")}</option>
      </SelectField>
    </div>
  );
}
