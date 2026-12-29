// One field of the form in the list of the panel.
import { memo } from "react";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import type { FormField, SignatureState } from "@/bindings";
import { cn } from "@/lib/utils";
import { pagesOfField } from "../formFieldBoxes";
import { FieldControl } from "./FieldControl";
import type { FormRow } from "./formRows";
import { OwnFieldEditor } from "./OwnFieldEditor";
import { SignatureFieldStatus } from "./SignatureFieldStatus";

export interface RowActions {
  change: (field: FormField, value: string | null) => void;
  /** Selects the row and shows its field on the page. */
  show: (row: FormRow) => void;
  /** The focus is in the row: marks its field, and the page stays. */
  mark: (row: FormRow) => void;
  editLayout: (field: FormField) => void;
}

interface Props {
  docPath: string;
  row: FormRow;
  value: string | null;
  isSelected: boolean;
  fileState: SignatureState | null;
  actions: RowActions;
}

/** Typing changes one value, so the other 499 rows of a form stay. */
export const FormFieldRow = memo(function FormFieldRow(props: Props) {
  const { docPath, row, isSelected, actions } = props;
  const { t } = useTranslation("workspace");
  const nameId = `form-field-${row.id}-name`;
  if (row.isDeleted) {
    return (
      <li className="space-y-1 py-3 text-xs">
        <p className="truncate font-medium line-through">{rowName(row, t)}</p>
        <p className="text-[var(--color-text-muted)]">{t("forms.own.deleted")}</p>
      </li>
    );
  }
  return (
    <li
      data-field-row={row.id}
      className={cn("space-y-2 px-2 py-2", isSelected && "bg-[var(--color-surface-selected)]")}
      onClick={() => actions.show(row)}
      onFocus={() => actions.mark(row)}
    >
      <RowTitle row={row} nameId={nameId} isSelected={isSelected} />
      {row.field && <FieldValue {...props} field={row.field} nameId={nameId} />}
      <RowFooter {...props} />
      {isSelected && row.pending && <OwnFieldEditor docPath={docPath} field={row.pending} />}
    </li>
  );
});

/** The click goes up to the row, so the whole row does the same. */
function RowTitle({ row, nameId, isSelected }: { row: FormRow; nameId: string; isSelected: boolean }) {
  const { t } = useTranslation("workspace");
  const name = rowName(row, t);
  return (
    <button
      type="button"
      data-row-title
      aria-pressed={isSelected}
      className="flex min-h-7 w-full min-w-0 items-center justify-between gap-2 rounded-[var(--radius-sm)] text-left text-xs"
    >
      <span
        id={nameId}
        title={name}
        className={cn("min-w-0 truncate", isSelected ? "font-bold" : "font-medium")}
      >
        {name}
        {row.field?.required && (
          <span className="ml-0.5 text-[var(--color-danger)]" aria-label={t("forms.required")}>
            *
          </span>
        )}
      </span>{" "}
      <span className="shrink-0 text-[var(--color-text-muted)]">{rowPlace(row, t)}</span>
    </button>
  );
}

function FieldValue({ row, field, value, nameId, fileState, actions }: Props & { field: FormField; nameId: string }) {
  if (field.signature !== null && field.kind === "signature") {
    return <SignatureFieldStatus state={field.signature} fileState={fileState} />;
  }
  return (
    <FieldControl
      id={`form-field-${row.id}`}
      labelledBy={nameId}
      field={field}
      value={value}
      editable={isEditable(field)}
      onChange={(next) => actions.change(field, next)}
    />
  );
}

function RowFooter({ row, value, actions }: Props) {
  const { t } = useTranslation("workspace");
  const { field } = row;
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 text-xs">
      <span className="text-[var(--color-text-muted)]">{rowNotes(row, t).join(" · ")}</span>
      {field && isEditable(field) && value !== null && (
        <button
          type="button"
          onClick={() => actions.change(field, null)}
          className="font-medium text-[var(--color-danger)] underline-offset-2 hover:underline"
        >
          {t("forms.clear")}
        </button>
      )}
      {field && row.pending === null && hasLayout(field) && (
        <button
          type="button"
          aria-label={t("forms.own.edit_layout", { name: field.name })}
          onClick={(event) => {
            // The row would select the value again.
            event.stopPropagation();
            actions.editLayout(field);
          }}
          className="font-medium underline-offset-2 hover:underline"
        >
          {t("forms.own.edit_layout_short")}
        </button>
      )}
    </div>
  );
}

function isEditable(field: FormField): boolean {
  return !field.read_only && field.kind !== "signature" && field.kind !== "button";
}

/** Only a text field and a checkbox of the user have a layout to edit. */
function hasLayout(field: FormField): boolean {
  return field.own && field.page_index !== null && (field.kind === "text" || field.kind === "checkbox");
}

function rowName({ field, pending }: FormRow, t: TFunction<"workspace">): string {
  // The program that made the time stamp also made up the name of its field.
  if (field?.signature === "time_stamp") return t("forms.time_stamp");
  return (pending?.name ?? field?.name) || t("forms.unnamed");
}

function rowPlace({ field, pending }: FormRow, t: TFunction<"workspace">): string {
  const pages = pending ? [pending.page] : field ? pagesOfField(field) : [];
  if (pages.length === 0) return t("forms.no_page");
  if (pages.length === 1) return t("forms.page", { page: pages[0] + 1 });
  return t("forms.pages", { pages: pages.map((page) => page + 1).join(", ") });
}

function rowNotes({ field, pending }: FormRow, t: TFunction<"workspace">): string[] {
  const kind = pending?.kind ?? field?.kind;
  return [
    kind !== undefined && field?.signature !== "time_stamp" && t(`forms.kind.${kind}`),
    field?.read_only && t("forms.read_only"),
    (field?.own || field === null) && t("forms.own.note"),
    pending !== null && (field === null ? t("forms.own.not_saved") : t("forms.own.new_place")),
  ].filter((note) => typeof note === "string");
}
