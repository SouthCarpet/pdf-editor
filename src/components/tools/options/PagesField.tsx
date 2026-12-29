// The fields for a choice of pages. Export, Extract and the steps of the
// Pipeline show the same ones, with the message beside the field.
import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { Input } from "@/components/ui/input";
import { readPageList, type PageChoiceValue, type PageListProblem } from "@/lib/pageList";
import { FieldError, SelectField } from "./fields";

function problemText(problem: PageListProblem, t: TFunction<"tools">): string {
  if (problem === "empty") return t("pages.empty");
  if (problem === "wrong") return t("pages.wrong");
  return t("pages.missing", { page: problem.missing });
}

interface PageListFieldProps {
  value: string;
  onChange: (value: string) => void;
  /** The number of pages of the document, when it is known. */
  total?: number;
}

export function PageListField({ value, onChange, total }: PageListFieldProps) {
  const { t } = useTranslation("tools");
  const id = useId();
  const { problem } = readPageList(value, total);
  return (
    <div className="k-field-block">
      <label className="k-label" htmlFor={id}>
        {t("pages.numbers")}
      </label>
      <Input
        id={id}
        type="text"
        value={value}
        placeholder="1-3, 5"
        aria-invalid={problem !== null}
        aria-describedby={problem !== null ? `${id}-problem` : undefined}
        onChange={(event) => onChange(event.target.value)}
      />
      {problem !== null && (
        <FieldError id={`${id}-problem`}>{problemText(problem, t)}</FieldError>
      )}
    </div>
  );
}

interface PagesFieldProps {
  value: PageChoiceValue;
  onChange: (value: PageChoiceValue) => void;
  total?: number;
  /** The name of the choice, when it is not "Pages". */
  label?: string;
  /** Offers the odd and the even pages too. */
  oddEven?: boolean;
}

export function PagesField({ value, onChange, total, label, oddEven }: PagesFieldProps) {
  const { t } = useTranslation("tools");
  return (
    <>
      <SelectField
        label={label ?? t("pages.label")}
        value={value.which}
        onChange={(which) => onChange({ ...value, which: which as PageChoiceValue["which"] })}
      >
        <option value="all">{t("pages.all")}</option>
        {oddEven && <option value="odd">{t("pages.odd")}</option>}
        {oddEven && <option value="even">{t("pages.even")}</option>}
        <option value="range">{t("pages.range")}</option>
      </SelectField>
      {value.which === "range" && (
        <PageListField
          value={value.text}
          total={total}
          onChange={(text) => onChange({ ...value, text })}
        />
      )}
    </>
  );
}
