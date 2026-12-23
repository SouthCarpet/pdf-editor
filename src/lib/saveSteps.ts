// The write steps of a save, shared by the manual saves (`documentSave.ts`)
// and the timed save (`timedSave.ts`).
//
// Plan 177 A1, fix round 1 (spec 6.8, Safe save): every write step goes into
// a work file (`WorkFiles`). The caller then replaces the target once with
// `commands.saveDocument` (atomic in Rust). A failed step leaves the target
// and the stores as they were.
import { commands, type Annotation, type AnnotationRef } from "@/bindings";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import type { DocId, SaveSnapshot } from "@/stores/documentStore";
import type { FormValues } from "@/stores/formDraftStore";
import { workingSource } from "@/lib/documentFiles";
import { sameStamp, stampOf } from "@/lib/fileStamp";
import { warnSignatureFields, writeFormDraft } from "@/lib/formDraftSave";
import { timedSaveOf } from "@/lib/saveSnapshot";
import { WorkFiles, type CommandError } from "@/lib/workFiles";

/** One step of a save: its value, or the error that stops the save. */
export type Step<T> = { ok: true; value: T } | { ok: false; error: CommandError };

/** What the work-file steps of a save wrote. */
export interface StagedWork {
  /** The work file that holds every step, or null when no step wrote. */
  file: string | null;
  /** The form values now in `file`, when form values were typed. */
  formValues: FormValues | null;
  /** The object of each written annotation, when annotations were pending. */
  annotations: (AnnotationRef | null)[] | null;
}

/** The error of a save whose base copy is gone or damaged. The base copy
 * holds everything from before the timed saves, so no other file may take
 * its place without a word to the user. */
export const BASE_COPY_MISSING: CommandError = { key: "base_copy_missing", data: {} };

/** The file that a save, a tool run or a print copy starts from. */
export async function checkedSource(docId: DocId): Promise<Step<string>> {
  const timedSave = timedSaveOf(docId);
  if (timedSave && !sameStamp(await stampOf(timedSave.basePath), timedSave.baseStamp)) {
    return { ok: false, error: BASE_COPY_MISSING };
  }
  return { ok: true, value: workingSource(docId) };
}

/**
 * Runs `save` with the work files of one save, then deletes them.
 *
 * Plan 177 A1, fix round 2, finding 1: `save` changes the stores as soon as
 * the target is replaced, before the cleanup starts. The cleanup then cannot
 * hide a save that is on disk, and a retry cannot write the same change a
 * second time. A cleanup that fails is `cleanupError` on the result of the
 * save (`deleteAll` never rejects).
 */
export async function withWorkFiles<T extends { cleanupError?: CommandError }>(
  save: (work: WorkFiles) => Promise<T>,
): Promise<T> {
  const work = new WorkFiles();
  let result: T;
  try {
    result = await save(work);
  } catch (reason) {
    await work.deleteAll();
    throw reason;
  }
  const cleanupError = await work.deleteAll();
  return cleanupError ? { ...result, cleanupError } : result;
}

/** The wire form of a pending annotation: without the client-only keys. */
function toWireAnnotation(annotation: ClientAnnotation): Annotation {
  const { __clientId: _id, __replaces: _replaces, __deleted: _deleted, ...wire } = annotation;
  void _id;
  void _deleted;
  const annotationWire = wire as Annotation;
  if (annotationWire.type !== "form_field" || annotationWire.source_field === undefined) {
    return annotationWire;
  }
  const { source_field: _source, ...field } = annotationWire;
  void _source;
  return _replaces === undefined ? field : { ...field, source_field: _replaces };
}

/** Writes `pending` onto `input` into `output`. The value is the object of
 * each written annotation, in `pending` order. */
export async function applyAnnotations(
  input: string,
  output: string,
  pending: readonly ClientAnnotation[],
): Promise<Step<(AnnotationRef | null)[]>> {
  const result = await commands.applyAnnotationsCmd({
    input,
    output,
    annotations: pending.filter((annotation) => !annotation.__deleted).map(toWireAnnotation),
    replaced: pending.flatMap((annotation) =>
      annotation.__replaces === undefined ? [] : [annotation.__replaces],
    ),
    job_id: crypto.randomUUID(),
  });
  if (result.status !== "ok") return { ok: false, error: result.error };
  let index = 0;
  const refs = pending.map((annotation) => (annotation.__deleted ? null : result.data[index++]));
  return { ok: true, value: refs };
}

/**
 * Plan 119 p1c: typed AcroForm values go first. The annotations then start
 * from the work file that holds them. `warn` tells the user about signature
 * fields; a timed save does not, because no user asked for it.
 */
export async function writeSteps(
  source: string,
  snapshot: SaveSnapshot,
  work: WorkFiles,
  warn = true,
): Promise<Step<StagedWork>> {
  const staged: StagedWork = { file: null, formValues: null, annotations: null };
  if (snapshot.formValues !== null) {
    const forms = await writeFormStep(source, snapshot.formValues, work, warn);
    if (!forms.ok) return forms;
    staged.formValues = forms.value.values;
    staged.file = forms.value.file;
  } else if (warn) {
    await warnBeforeAnnotationSave(source);
  }
  if (snapshot.annotations.length === 0) return { ok: true, value: staged };
  const input = staged.file ?? source;
  const annotations = await writeAnnotationStep(input, snapshot.annotations, work);
  if (!annotations.ok) return annotations;
  return { ok: true, value: { ...staged, ...annotations.value } };
}

export async function writeFormStep(
  source: string,
  typed: FormValues,
  work: WorkFiles,
  warn: boolean,
): Promise<Step<{ values: FormValues; file: string | null }>> {
  const path = await work.newFile("form");
  if (path.status === "error") return { ok: false, error: path.error };
  const written = await writeFormDraft(typed, source, path.data, warn);
  if (!written.ok) return written;
  return { ok: true, value: { values: written.values, file: written.wrote ? path.data : null } };
}

async function writeAnnotationStep(
  input: string,
  pending: readonly ClientAnnotation[],
  work: WorkFiles,
): Promise<Step<{ file: string; annotations: (AnnotationRef | null)[] }>> {
  const path = await work.newFile("annotations");
  if (path.status === "error") return { ok: false, error: path.error };
  const refs = await applyAnnotations(input, path.data, pending);
  if (!refs.ok) return refs;
  return { ok: true, value: { file: path.data, annotations: refs.value } };
}

async function warnBeforeAnnotationSave(source: string): Promise<void> {
  const fields = await commands.readFormFieldsCmd(source);
  if (fields.status === "ok") warnSignatureFields(fields.data);
}
