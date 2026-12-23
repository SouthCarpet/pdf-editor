// Plan 119 p1c: the one save for typed AcroForm values. The Forms panel's
// "Save filled copy" button and the shared document save (toolbar, Ctrl+S,
// the close guard) both call it, so a typed value is written the same way
// whichever of them asks.
import { commands, type FormField, type FormValueUpdate } from "@/bindings";
import { useDocuments, type DocId } from "@/stores/documentStore";
import { NO_FORM_DRAFT, useFormDrafts, type FormValues } from "@/stores/formDraftStore";
import i18n from "@/i18n";
import { workingSource } from "@/lib/documentFiles";
import { runInSaveQueue } from "@/lib/saveQueue";
import { toast } from "@/components/ui/toast";
import type { CommandError } from "@/lib/workFiles";

export type FormDraftSaveResult = { ok: true } | { ok: false; error: CommandError };

/** What `writeFormDraft` wrote: the values that are now in the file, and
 * whether a file was written (false when no value differed). */
export type FormDraftWrite =
  | { ok: true; values: FormValues; wrote: boolean }
  | { ok: false; error: CommandError };

/** The fields whose value in `values` differs from `baseline`, as updates. */
export function changedFields(
  fields: FormField[] | null,
  values: FormValues,
  baseline: FormValues,
): FormValueUpdate[] {
  if (!fields) return [];
  return fields
    .filter((field) => values[field.id] !== baseline[field.id])
    .map((field) => ({ field_id: field.id, value: values[field.id] ?? null }));
}

export function fieldValues(fields: readonly FormField[]): FormValues {
  return Object.fromEntries(fields.map((field) => [field.id, field.value]));
}

/** The form reader identifies signature fields but does not validate signatures.
 * Warn for empty signature fields too, before any PDF bytes are replaced. */
export function warnSignatureFields(fields: readonly FormField[]): void {
  if (fields.some((field) => field.kind === "signature")) {
    toast({ title: i18n.t("workspace:save_toast.signature_warning") });
  }
}

/** The values typed in `docId` so far, saved or not. */
export function typedFormValues(docId: DocId): FormValues {
  return (useFormDrafts.getState().byDoc[docId] ?? NO_FORM_DRAFT).values;
}

/**
 * Writes the values `typed` into `output`, starting from `input`. `typed` is
 * what the user had typed when the save started: a value typed while the
 * file writes stays unsaved (plan 119 p1b). Changes no store state, so a
 * save with more steps marks the values saved only after its last step (fix
 * round 1, finding 3).
 */
export async function writeFormDraft(
  typed: FormValues,
  input: string,
  output: string,
): Promise<FormDraftWrite> {
  const read = await commands.readFormFieldsCmd(input);
  if (read.status === "error") return { ok: false, error: read.error };
  warnSignatureFields(read.data);

  const inFile = fieldValues(read.data);
  const values = { ...inFile, ...typed };
  const updates = changedFields(read.data, values, inFile);
  if (updates.length === 0) return { ok: true, values, wrote: false };
  const result = await commands.setFormValuesCmd({
    input,
    output,
    updates,
    job_id: crypto.randomUUID(),
  });
  if (result.status === "error") return { ok: false, error: result.error };
  return { ok: true, values, wrote: true };
}

/**
 * Writes the typed values of `docId` into `output` (one step; Rust replaces
 * `output` atomically), starting from the latest saved copy. The document
 * then shows `output`, unless no typed value differed from the file and
 * nothing was written. Runs in the save queue of the document.
 */
export function saveFormDraft(docId: DocId, output: string): Promise<FormDraftSaveResult> {
  return runInSaveQueue(docId, () => writeFormDraftTo(docId, output));
}

async function writeFormDraftTo(docId: DocId, output: string): Promise<FormDraftSaveResult> {
  const written = await writeFormDraft(typedFormValues(docId), workingSource(docId), output);
  if (!written.ok) return written;
  // Marked before the document switches to the new copy, so the panel never
  // shows the written values as unsaved for a moment.
  useFormDrafts.getState().markSaved(docId, written.values);
  if (written.wrote) useDocuments.getState().setSavedPath(docId, output);
  return { ok: true };
}
