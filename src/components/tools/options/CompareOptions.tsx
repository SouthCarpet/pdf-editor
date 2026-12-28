// The options of the Compare panel: the mode, and how exact a visual run is.
import { useTranslation } from "react-i18next";
import { RadioField, SliderField } from "./fields";
import type { CompareMode, CompareOptionsValue } from "./defaults";
export { DEFAULT_COMPARE_OPTIONS } from "./defaults";
export type { CompareOptionsValue } from "./defaults";

interface Props {
  value: CompareOptionsValue;
  onChange: (next: CompareOptionsValue) => void;
}

export function CompareOptions({ value, onChange }: Props) {
  const { t } = useTranslation("workspace");
  const modeLabels: Record<CompareMode, string> = {
    visual: t("compare.options.visual"),
    text: t("compare.options.text"),
  };
  function set<K extends keyof CompareOptionsValue>(key: K, next: CompareOptionsValue[K]) {
    onChange({ ...value, [key]: next });
  }
  return (
    <div className="space-y-4">
      <fieldset className="k-radio-group k-radio-group--row" aria-label={t("compare.options.mode")}>
        {(["visual", "text"] as CompareMode[]).map((m) => (
          <RadioField
            key={m}
            name="compare-mode"
            label={modeLabels[m]}
            checked={value.mode === m}
            onChange={() => set("mode", m)}
          />
        ))}
      </fieldset>

      {value.mode === "visual" && (
        <div className="space-y-4 border-t border-[var(--color-border)] pt-4">
          <SliderField
            label={t("compare.options.dpi")}
            ariaLabel={t("compare.options.visual_dpi")}
            value={value.visualDpi}
            min={72}
            max={300}
            onChange={(v) => set("visualDpi", v)}
          />
          <SliderField
            label={t("compare.options.tolerance")}
            ariaLabel={t("compare.options.visual_tolerance")}
            value={value.visualTolerancePercent}
            min={0}
            max={10}
            step={0.5}
            unit="%"
            onChange={(v) => set("visualTolerancePercent", v)}
          />
        </div>
      )}
    </div>
  );
}
