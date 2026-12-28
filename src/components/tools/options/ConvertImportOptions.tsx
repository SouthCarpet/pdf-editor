// The page around an imported picture, for the tool page and for the step of
// the Pipeline.
import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { Orientation, PageSize } from "@/bindings";
import { Input } from "@/components/ui/input";
import { importPageProblem, OWN_SIDE_MM, type ConvertImportOptionsValue } from "./defaults";
import { FieldError, SelectField } from "./fields";

interface MillimetresProps {
  label: string;
  value: number;
  onChange: (value: number) => void;
  /** The line that says what is wrong with the value. */
  describedBy?: string;
}

function Millimetres({ label, value, onChange, describedBy }: MillimetresProps) {
  const id = useId();
  return (
    <div className="k-field-block">
      <label className="k-label" htmlFor={id}>
        {label}
      </label>
      <Input
        id={id}
        type="number"
        min={0}
        value={value}
        aria-invalid={describedBy !== undefined}
        aria-describedby={describedBy}
        onChange={(event) => onChange(Number(event.target.value))}
      />
    </div>
  );
}

interface Props {
  value: ConvertImportOptionsValue;
  onChange: (next: ConvertImportOptionsValue) => void;
}

export function ConvertImportOptions({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  const problemId = useId();
  const problem = importPageProblem(value);
  const wrong = (kind: typeof problem) => (problem === kind ? problemId : undefined);
  return (
    <div className="space-y-4">
      <SelectField
        label={t("convert_import.page_size")}
        value={value.size}
        onChange={(size) => onChange({ ...value, size: size as PageSize })}
      >
        <option value="picture">{t("convert_import.size_picture")}</option>
        <option value="a4">A4</option>
        <option value="letter">US Letter</option>
        <option value="legal">US Legal</option>
        <option value="own">{t("convert_import.size_own")}</option>
      </SelectField>
      {value.size === "own" && (
        <div className="grid grid-cols-2 gap-3">
          <Millimetres
            label={t("convert_import.width")}
            value={value.width_mm}
            describedBy={wrong("size")}
            onChange={(width_mm) => onChange({ ...value, width_mm })}
          />
          <Millimetres
            label={t("convert_import.height")}
            value={value.height_mm}
            describedBy={wrong("size")}
            onChange={(height_mm) => onChange({ ...value, height_mm })}
          />
        </div>
      )}
      {problem === "size" && (
        <FieldError id={problemId}>
          {t("convert_import.size_wrong", { from: OWN_SIDE_MM.from, to: OWN_SIDE_MM.to })}
        </FieldError>
      )}
      {value.size !== "picture" && (
        <SelectField
          label={t("convert_import.orientation")}
          value={value.orientation}
          onChange={(orientation) => onChange({ ...value, orientation: orientation as Orientation })}
        >
          <option value="auto">{t("convert_import.orientation_auto")}</option>
          <option value="portrait">{t("convert_import.orientation_portrait")}</option>
          <option value="landscape">{t("convert_import.orientation_landscape")}</option>
        </SelectField>
      )}
      <Millimetres
        label={t("convert_import.margins")}
        value={value.margin_mm}
        describedBy={wrong("margins")}
        onChange={(margin_mm) => onChange({ ...value, margin_mm })}
      />
      {problem === "margins" && (
        <FieldError id={problemId}>{t("convert_import.margins_wrong")}</FieldError>
      )}
    </div>
  );
}
