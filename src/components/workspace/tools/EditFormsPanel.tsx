import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentProps,
  type RefObject,
} from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { commands, type DetectedFormField, type FormField, type OwnFieldKind } from "@/bindings";
import { NO_ANNOTATIONS, useAnnotations } from "@/stores/annotationsStore";
import { pagesOfField } from "../formFieldBoxes";
import { selectSavedOwnField } from "../savedOwnFields";
import { useAutosave } from "@/hooks/useAutosave";
import { useSignatureState } from "@/hooks/useSignatureState";
import { workingSource } from "@/lib/documentFiles";
import { saveFailureText, saveForms } from "@/lib/documentSave";
import { commandErrorText } from "@/lib/saveError";
import { changedFields } from "@/lib/formDraftSave";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { NO_FORM_DRAFT, useFormDrafts } from "@/stores/formDraftStore";
import { useOpenForm } from "@/stores/openFormStore";
// Plan 050 task D2 (added block): scanned pages have no AcroForm, so the
// empty state offers geometry detection instead of only an OCR hint.
import { DetectFieldsSection } from "./DetectFieldsSection";
import { FormFieldRow, type RowActions } from "./FormFieldRow";
import { formRows, type FormRow } from "./formRows";
import { OwnFieldsSection } from "./OwnFieldsSection";

interface Props {
  docPath: string;
  onSelectPage?: (pageIndex: number) => void;
  detectedFields?: DetectedFormField[] | null;
  onDetectedFields?: (fields: DetectedFormField[]) => void;
  /** PDF-point page size (scale-1 viewport). Workspace should pass `basePageSize`. */
  pageSize?: { width: number; height: number };
  // Plan 050 task D2-UX-2 (R7a): forwarded to `DetectFieldsSection` so the
  // auto-detect dedup survives this panel remounting. Optional so a caller
  // that never triggers `requestAutoDetectForms` (a raw render in a test,
  // say) does not have to invent one; a local fallback ref is used instead
  // — it just will not survive ITS OWN remounts, which matches the
  // pre-R7a behaviour for that caller.
  autoDetectHandledRef?: RefObject<number>;
  fieldPlacement?: OwnFieldKind | null;
  onFieldPlacementChange?: (kind: OwnFieldKind | null) => void;
  selectedOwnFieldId?: string | null;
  onSelectOwnField?: (id: string | null) => void;
  pageBox?: readonly number[];
}

type DraftValues = Record<string, string | null>;
interface FieldState {
  path: string;
  fields: FormField[] | null;
}

const noop = () => { };
const NO_FORM_FIELDS: FormField[] = [];
const DEFAULT_PAGE_BOX = [0, 0, 612, 792];

export function EditFormsPanel({
  docPath,
  onSelectPage = noop,
  detectedFields = null,
  onDetectedFields,
  autoDetectHandledRef,
  pageSize,
  fieldPlacement = null,
  onFieldPlacementChange = noop,
  selectedOwnFieldId = null,
  onSelectOwnField = noop,
  pageBox = DEFAULT_PAGE_BOX,
}: Props) {
  const fallbackAutoDetectHandledRef = useRef(0);
  const { t } = useTranslation("workspace");
  const activePage = useWorkspace((state) => state.activePage);
  const form = useFormPanelState(docPath);
  const items = useAnnotations((state) => state.byDoc[docPath] ?? NO_ANNOTATIONS);
  const rows = useMemo(() => formRows(form.fields ?? NO_FORM_FIELDS, items), [form.fields, items]);
  const pendingRow = rows.find((row) => row.pending?.__clientId === selectedOwnFieldId);
  const isInFile = form.fields !== null && form.fields.length > 0;

  if (form.fields === null) {
    return (
      <section aria-labelledby="forms-title" className="space-y-2">
        <PanelTitle />
        <p className="text-xs text-[var(--color-text-muted)]">{t("forms.loading")}</p>
      </section>
    );
  }

  const detection: ComponentProps<typeof DetectFieldsSection> = {
    docPath,
    pageIndex: activePage,
    fields: detectedFields,
    onDetected: onDetectedFields ?? noop,
    autoDetectHandledRef: autoDetectHandledRef ?? fallbackAutoDetectHandledRef,
    pageSize,
  };
  return (
    <section aria-labelledby="forms-title" className="space-y-3">
      <PanelTitle />
      <OwnFieldsSection
        docPath={docPath}
        activePage={activePage}
        placement={fieldPlacement}
        onPlacementChange={onFieldPlacementChange}
        selected={pendingRow?.pending ?? null}
        pageBox={pageBox}
      />
      {rows.length > 0 && (
        <FieldList
          docPath={docPath}
          rows={rows}
          values={form.values}
          dirtyCount={form.dirtyCount}
          pendingRowId={pendingRow?.id ?? null}
          onUpdate={form.updateValue}
          onSelectPage={onSelectPage}
          onSelectOwnField={onSelectOwnField}
        />
      )}
      {isInFile && <SaveButton {...form} />}
      {/* Plan 119 p1c: a page of this document may hold printed boxes
          that are no form field (a scan appended to a form). The key: the
          state of this part belongs to one page. */}
      <DetectFieldsSection key={activePage} {...detection} hasNativeFields={isInFile} />
      <SaveStatus saved={form.saved} err={form.err} />
    </section>
  );
}

interface FieldListProps {
  docPath: string;
  rows: FormRow[];
  values: DraftValues;
  dirtyCount: number;
  /** The row whose field waits for a save and is selected on the page. */
  pendingRowId: string | null;
  onUpdate: (field: FormField, value: string | null) => void;
  onSelectPage: (pageIndex: number) => void;
  onSelectOwnField: (id: string | null) => void;
}

function FieldList({ docPath, rows, values, dirtyCount, pendingRowId, ...on }: FieldListProps) {
  const { t } = useTranslation("workspace");
  const selection = useOpenForm((form) => (form.docPath === docPath ? form.selection : null));
  const selectedId = pendingRowId ?? selection?.fieldId ?? null;
  const listRef = useRef<HTMLUListElement>(null);
  const actions = useRowActions(docPath, on);
  const isSigned = rows.some((row) => row.field?.signature === "signed");
  const signedFile = useSignatureState(isSigned ? docPath : null);

  // A click on the page: the row comes into view, and typing goes to its value.
  useEffect(() => {
    if (selection?.by !== "page") return;
    const row = findRow(listRef.current, selection.fieldId);
    row?.scrollIntoView?.({ block: "nearest" });
    const control = row?.querySelector<HTMLElement>(CONTROL) ?? row?.querySelector<HTMLElement>(TITLE);
    control?.focus({ preventScroll: true });
  }, [selection]);
  useEffect(() => {
    if (pendingRowId === null) return;
    const row = findRow(listRef.current, pendingRowId);
    row?.scrollIntoView?.({ block: "nearest" });
    // "Edit layout" goes away with its click, and the page has no focus.
    if (document.activeElement === document.body) {
      row?.querySelector<HTMLElement>(TITLE)?.focus({ preventScroll: true });
    }
  }, [pendingRowId]);

  return (
    <>
      <div className="flex items-center justify-between text-xs">
        <span className="text-[var(--color-text-muted)]">
          {t("forms.field_count", { count: rows.length })}
        </span>
        {dirtyCount > 0 && (
          <span className="font-medium text-[var(--color-warning-text)]">
            {t("forms.unsaved_count", { count: dirtyCount })}
          </span>
        )}
      </div>
      <ul
        ref={listRef}
        aria-labelledby="forms-title"
        className="max-h-[480px] divide-y divide-[var(--color-border)] overflow-auto border-y border-[var(--color-border)]"
      >
        {rows.map((row) => (
          <FormFieldRow
            key={row.id}
            docPath={docPath}
            row={row}
            value={values[row.id] ?? null}
            isSelected={row.id === selectedId}
            fileState={signedFile?.state ?? null}
            actions={actions}
          />
        ))}
      </ul>
    </>
  );
}

const CONTROL = "input:enabled, select:enabled, textarea:enabled";
const TITLE = "[data-row-title]";

function findRow(list: HTMLElement | null, id: string): HTMLElement | null {
  const rows = list?.querySelectorAll<HTMLElement>("[data-field-row]") ?? [];
  return [...rows].find((row) => row.dataset.fieldRow === id) ?? null;
}

function useRowActions(
  docPath: string,
  { onUpdate, onSelectPage, onSelectOwnField }: Pick<FieldListProps, "onUpdate" | "onSelectPage" | "onSelectOwnField">,
): RowActions {
  return useMemo(() => {
    const { select } = useOpenForm.getState();
    return {
      change: onUpdate,
      show: ({ field, pending }) => {
        if (pending !== null) return onSelectOwnField(pending.__clientId);
        if (field === null) return;
        onSelectOwnField(null);
        select(field.id, "list");
        const pages = pagesOfField(field);
        const isInView = pages.includes(useWorkspace.getState().activePage);
        if (!isInView && pages.length > 0) onSelectPage(pages[0]);
      },
      mark: ({ field, pending }) => {
        if (field === null || pending !== null) return;
        onSelectOwnField(null);
        select(field.id, "focus");
      },
      editLayout: (field) => {
        const id = selectSavedOwnField(docPath, field);
        if (id !== null) onSelectOwnField(id);
      },
    };
  }, [docPath, onSelectOwnField, onSelectPage, onUpdate]);
}

function SaveButton({ busy, dirtyCount, onSave }: Pick<FormPanelState, "busy" | "dirtyCount" | "onSave">) {
  const { t } = useTranslation("workspace");
  return (
    <>
      <Button className="w-full" disabled={busy || dirtyCount === 0} onClick={onSave}>
        {busy ? t("forms.saving") : t("forms.save_copy")}
      </Button>
      <p className="text-[10px] leading-relaxed text-[var(--color-text-muted)]">
        {t("forms.live_form_note")}
      </p>
    </>
  );
}

type FormPanelState = ReturnType<typeof useFormPanelState>;

/** Reads the fields of the latest saved copy and owns the draft, save and
 * status state of the panel. */
function useFormPanelState(docPath: string) {
  const [fieldState, setFieldState] = useState<FieldState>({
    path: docPath,
    fields: null,
  });
  // Plan 119 p1: the values in the file stay local; what the user typed
  // and what the last save wrote live in `formDraftStore`, so they survive
  // this panel unmounting on a sub-tool switch.
  // Plan 119 p1b: "the file" is the latest saved copy, the same file the
  // page view shows. It is read again after every save.
  const [fileValues, setFileValues] = useState<DraftValues>({});
  const savedRevision = useDocuments((state) => state.documents.get(docPath)?.savedRevision ?? 0);
  const draft = useFormDrafts((state) => state.byDoc[docPath] ?? NO_FORM_DRAFT);
  const setDraftValue = useFormDrafts((state) => state.setValue);
  const values = useMemo(() => ({ ...fileValues, ...draft.values }), [fileValues, draft]);
  // Plan 177 A3 P4: after a timed save the user's file holds these values too.
  const timedValues = useDocuments(
    (state) => state.documents.get(docPath)?.timedSave?.written?.formValues,
  );
  const savedValues = useMemo(
    () => ({ ...fileValues, ...draft.saved, ...timedValues }),
    [fileValues, draft, timedValues],
  );
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      const result = await commands.readFormFieldsCmd(workingSource(docPath));
      if (cancelled) return;
      if (result.status === "error") {
        setErr(commandErrorText(result.error));
        setSaved(false);
        setFieldState({ path: docPath, fields: [] });
        return;
      }
      const seed = Object.fromEntries(result.data.map((field) => [field.id, field.value]));
      setFileValues(seed);
      setErr(null);
      setSaved(false);
      setFieldState({ path: docPath, fields: result.data });
    })();
    return () => {
      cancelled = true;
    };
  }, [docPath, savedRevision]);

  useAutosave(docPath, { tool: "forms", values }, 5000);

  const fields = fieldState.path === docPath ? fieldState.fields : null;
  useEffect(() => {
    if (fields !== null) useOpenForm.getState().showFields(docPath, fields);
  }, [docPath, fields]);
  useEffect(() => () => useOpenForm.getState().close(), []);
  // Unsaved: changed since the last save. `saveForms` sends the values that
  // differ from the file the save starts from.
  const dirtyCount = useMemo(
    () => changedFields(fields, values, savedValues).length,
    [fields, savedValues, values]
  );

  const updateValue = useCallback(
    (field: FormField, value: string | null) => {
      const { kind, page_index, rect, boxes, multiline } = field;
      setDraftValue(docPath, field.id, value, { kind, page_index, rect, boxes, multiline });
      setSaved(false);
    },
    [docPath, setDraftValue],
  );

  async function onSave() {
    if (dirtyCount === 0) return;
    setBusy(true);
    setErr(null);
    setSaved(false);
    try {
      // Plan 119 p1b: the save writes the values typed when it starts. A
      // value typed while it writes is not in the file and stays unsaved.
      const result = await saveForms(docPath);
      if (result.outcome === "failed") setErr(saveFailureText(result.error));
      setSaved(result.outcome === "saved");
    } finally {
      setBusy(false);
    }
  }

  return { fields, values, dirtyCount, busy, err, saved, updateValue, onSave };
}

function SaveStatus({ saved, err }: { saved: boolean; err: string | null }) {
  const { t } = useTranslation("workspace");
  return (
    <>
      {saved && (
        <p role="status" className="text-xs text-[var(--color-success)]">
          {t("forms.saved")}
        </p>
      )}
      {err && (
        <p role="alert" className="text-xs text-[var(--color-danger)]">
          {err}
        </p>
      )}
    </>
  );
}

function PanelTitle() {
  const { t } = useTranslation("workspace");
  return (
    <div>
      <h3 id="forms-title" tabIndex={-1} className="text-sm font-semibold outline-none">
        {t("forms.title")}
      </h3>
      <p className="mt-1 text-[11px] leading-relaxed text-[var(--color-text-muted)]">
        {t("forms.description")}
      </p>
    </div>
  );
}
