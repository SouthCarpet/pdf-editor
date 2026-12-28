// The options of Optimize, for the tool page and for the step of the Pipeline.
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { CheckField, SelectField } from "./fields";
import type { OptimizeOptionsValue } from "./defaults";

export type { OptimizeOptionsValue } from "./defaults";
export { DEFAULT_OPTIMIZE_OPTIONS } from "./defaults";

interface Props {
  value: OptimizeOptionsValue;
  onChange: (next: OptimizeOptionsValue) => void;
}

/** PDF/A-2b holds what a normal PDF of today holds, transparency included. */
const DEFAULT_PDFA_VERSION = 2;

export function OptimizeOptions({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  const set = <K extends keyof OptimizeOptionsValue>(key: K, next: OptimizeOptionsValue[K]) =>
    onChange({ ...value, [key]: next });

  return (
    <div className="space-y-3">
      <CheckField
        label={t("optimize.linearize")}
        checked={value.linearize}
        onChange={(v) => set("linearize", v)}
      />
      <CheckField
        label={t("optimize.remove_unused")}
        checked={value.remove_unused}
        onChange={(v) => set("remove_unused", v)}
      />
      <CheckField
        label={t("optimize.subset_fonts")}
        checked={value.subset_fonts}
        onChange={(v) => set("subset_fonts", v)}
      />
      <CheckField
        label={t("optimize.object_streams")}
        checked={value.object_streams}
        onChange={(v) => set("object_streams", v)}
      />
      <CheckField
        label={t("optimize.flatten_annotations")}
        checked={value.flatten_annotations}
        onChange={(v) => set("flatten_annotations", v)}
      />
      {value.flatten_annotations && (
        <SubOptions>
          <CheckField
            label={t("optimize.flatten_include_forms")}
            checked={value.flatten_include_forms}
            onChange={(v) => set("flatten_include_forms", v)}
          />
        </SubOptions>
      )}
      <CheckField
        label={t("optimize.strip_metadata")}
        checked={value.strip_metadata}
        onChange={(v) => set("strip_metadata", v)}
      />
      <CheckField
        label={t("optimize.remove_form_data")}
        checked={value.remove_form_data}
        onChange={(v) => set("remove_form_data", v)}
      />
      <CheckField
        label={t("optimize.pdfa")}
        checked={value.convert_pdfa !== null}
        onChange={(v) => set("convert_pdfa", v ? DEFAULT_PDFA_VERSION : null)}
      />
      {value.convert_pdfa !== null && (
        <SubOptions>
          <SelectField
            label={t("optimize.pdfa_version")}
            value={String(value.convert_pdfa)}
            onChange={(v) => set("convert_pdfa", Number(v))}
          >
            <option value={1}>PDF/A-1b</option>
            <option value={2}>PDF/A-2b</option>
            <option value={3}>PDF/A-3b</option>
          </SelectField>
        </SubOptions>
      )}
    </div>
  );
}

/** What belongs to a ticked box. It sits indented under it, with no side stripe
 * (slop catalog). */
function SubOptions({ children }: { children: ReactNode }) {
  return <div className="ml-7 space-y-4">{children}</div>;
}
