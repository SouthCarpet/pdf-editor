// The value of one form field: a box to tick, a list, or a text.
import { useTranslation } from "react-i18next";
import type { FormField } from "@/bindings";

interface ControlProps {
  id: string;
  /** The element with the name of the field. */
  labelledBy: string;
  field: FormField;
  value: string | null;
  editable: boolean;
  onChange: (value: string | null) => void;
}

function isChecked(value: string | null): boolean {
  return value !== null && value !== "Off";
}

export function FieldControl(props: ControlProps) {
  switch (props.field.kind) {
    case "checkbox":
      return <CheckboxControl {...props} />;
    case "radio":
    case "choice":
      return <ChoiceControl {...props} />;
    case "text":
      return <TextControl {...props} />;
    // A signature has its own words, and a button has no value.
    default:
      return null;
  }
}

function CheckboxControl({ id, labelledBy, field, value, editable, onChange }: ControlProps) {
  const { t } = useTranslation("workspace");
  const onValue = field.options[0] ?? "Yes";
  const checked = isChecked(value);
  return (
    <label htmlFor={id} className="flex items-center gap-2 text-xs text-[var(--color-text-muted)]">
      <span className="k-check">
        <input className="k-check-input"
          id={id}
          type="checkbox"
          aria-labelledby={labelledBy}
          disabled={!editable}
          checked={checked}
          onChange={(event) => onChange(event.target.checked ? onValue : null)}
        />
        <svg className="k-check-mark" viewBox="0 0 12 12" aria-hidden="true"><path className="k-check-tick" pathLength="1" d="M2 6 5 9 10 3" /></svg>
      </span>
      {checked ? t("forms.checked") : t("forms.not_checked")}
    </label>
  );
}

function ChoiceControl({ id, labelledBy, field, value, editable, onChange }: ControlProps) {
  const { t } = useTranslation("workspace");
  const options =
    value !== null && !field.options.includes(value) ? [value, ...field.options] : field.options;
  return (
    <span className="k-select-wrap min-w-0 flex-1">
      <select
        id={id}
        aria-labelledby={labelledBy}
        disabled={!editable}
        value={value ?? ""}
        onChange={(event) => onChange(event.target.value || null)}
        className="k-select min-w-0 w-full"
      >
        <option value="">{t("forms.no_value")}</option>
        {options.map((option) => (
          <option key={option} value={option}>
            {option}
          </option>
        ))}
      </select>
    </span>
  );
}

function TextControl({ id, labelledBy, field, value, editable, onChange }: ControlProps) {
  const { t } = useTranslation("workspace");
  const shared = {
    id,
    "aria-labelledby": labelledBy,
    disabled: !editable,
    placeholder: value === null ? t("forms.no_value") : undefined,
  };
  if (field.multiline) {
    return (
      <textarea
        {...shared}
        value={value ?? ""}
        onChange={(event) => onChange(event.target.value)}
        className="k-input k-textarea min-w-0 w-full"
      />
    );
  }
  return (
    <input
      {...shared}
      type="text"
      // A box of one line drops a line break and joins the two words.
      value={(value ?? "").replace(/\r\n|\r|\n/g, " ")}
      onChange={(event) => onChange(event.target.value)}
      className="k-input min-w-0 w-full"
    />
  );
}
