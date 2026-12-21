// Plan 060 task T1 (R2): the one save flow for a document's pending
// work (form fills and free-text annotations, both tracked as
// `ClientAnnotation`s in `annotationsStore`, keyed by document path).
//
// Before this task the same few lines existed twice - once in
// `CloseGuardDialog` (window/tab close) and once in `DetectFieldsSection`
// (the Forms panel's "Save filled copy") - and neither remembered a path
// it had already asked for, so every save re-opened the file dialog. This
// module is the single place both call, plus the new global toolbar
// Save / Save as.
//
// Plan 177 A1, fix round 1 (spec 6.8, Safe save): every write step goes
// into a work file (`WorkFiles`), the target is replaced once with
// `commands.saveDocument` (atomic in Rust), and the stores change only
// after that replace. A failed step or a failed replace leaves the target
// and the stores as they were.
import { commands, type Annotation, type AnnotationRef } from "@/bindings";
import i18n from "@/i18n";
import { toast } from "@/components/ui/toast";
import { pickSavePath } from "@/tauri/bridge";
import { useAppStore } from "@/stores/appStore";
import { clearAnnotationFieldLinks } from "@/stores/annotationHistory";
import {
  NO_ANNOTATIONS,
  useAnnotations,
  type ClientAnnotation,
} from "@/stores/annotationsStore";
import { useDocuments, type DocId } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { keepFilledMarks } from "@/components/workspace/filledFieldsState";
import { historyStore } from "@/stores/historyStore";
import { usePrefillStore } from "@/stores/prefillStore";
import { warnSignatureFields, writeFormDraft } from "@/lib/formDraftSave";
import { hasUnsavedWork } from "@/lib/unsavedWork";
import { hasDirtyFormDraft, useFormDrafts, type FormValues } from "@/stores/formDraftStore";
import { WorkFiles, type CommandError } from "@/lib/workFiles";

/** Directory the save dialog should open in: the user's default folder when
 * set, otherwise the document's parent folder (today's behaviour). */
export function saveDialogDefaultDir(
  docPath: string,
  defaultSaveFolder: string | null,
): string {
  if (defaultSaveFolder) return defaultSaveFolder;
  const slash = Math.max(docPath.lastIndexOf("/"), docPath.lastIndexOf("\\"));
  if (slash <= 0) return "";
  return docPath.slice(0, slash);
}

function joinDir(dir: string, file: string): string {
  if (!dir) return file;
  const sep = dir.includes("\\") ? "\\" : "/";
  return dir.endsWith("/") || dir.endsWith("\\") ? `${dir}${file}` : `${dir}${sep}${file}`;
}

function suggestedSaveFileName(docPath: string, existingPath: string | null): string {
  const source = existingPath ?? docPath.replace(/\.pdf$/i, ".annotated.pdf");
  return source.split(/[\\/]/).pop() ?? source;
}

/**
 * - "saved": the write succeeded (or there was nothing pending to write).
 * - "nothing-to-save": the document is dirty, but its only unsaved work is
 *   something no command can flush (e.g. an in-progress text-run edit -
 *   Edit > Text has to be Applied first).
 * - "cancelled": the user closed the save-path dialog without picking one.
 * - "failed": the save-path dialog resolved, but the write itself errored.
 */
export type SaveOutcome = "saved" | "nothing-to-save" | "cancelled" | "failed";

/** The error of a failed command, as the bindings give it. */
export type ToolError = CommandError;

/**
 * The result of a save. A failed save carries the error of the step that
 * failed. `cleanupError` is set when a work file of the save could not be
 * deleted: `outcome` stays what the save did, and the next app start
 * deletes the file.
 */
export type SaveResult =
  | { outcome: "failed"; error: ToolError; cleanupError?: ToolError }
  | { outcome: Exclude<SaveOutcome, "failed">; cleanupError?: ToolError };

export interface SaveDocumentOptions {
  /** "Uložiť ako": always ask for a path, even if this document already
   * has one from an earlier save. */
  forcePrompt?: boolean;
}

/** One step of a save: its value, or the error that stops the save. */
type Step<T> = { ok: true; value: T } | { ok: false; error: ToolError };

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

/** Plan 119 p1: the file that holds every value saved so far. Each save
 * and each print copy starts from it, so a second save keeps the values
 * of the first one instead of starting from the original again. */
export function latestSavedSource(docId: DocId): string {
  return useDocuments.getState().documents.get(docId)?.savedPath ?? docId;
}

/** Writes `pending` onto `input` into `output`. The value is the object of
 * each written annotation, in `pending` order. */
async function applyAnnotations(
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
 * Writes a flattened copy for printing through the same Rust apply path as
 * Save, without changing the open document, its save path, or pending state.
 * An empty pending list still writes a temporary copy of the source PDF.
 */
export async function writePendingAnnotationsCopy(
  docId: DocId,
  output: string,
): Promise<boolean> {
  const pending = useAnnotations.getState().byDoc[docId] ?? NO_ANNOTATIONS;
  return (await applyAnnotations(latestSavedSource(docId), output, pending)).ok;
}

/** What the work-file steps of a save wrote. */
interface StagedWork {
  /** The work file that holds every step, or null when no step wrote. */
  file: string | null;
  /** The form values now in `file`, when form values were typed. */
  formValues: FormValues | null;
  /** The object of each written annotation, when annotations were pending. */
  annotations: (AnnotationRef | null)[] | null;
}

export async function saveDocument(
  docId: DocId,
  options: SaveDocumentOptions = {},
): Promise<SaveResult> {
  const pending = useAnnotations.getState().byDoc[docId] ?? NO_ANNOTATIONS;
  const formValuesTyped = hasDirtyFormDraft(docId);
  if (pending.length === 0 && !formValuesTyped) {
    return { outcome: hasUnsavedWork(docId) ? "nothing-to-save" : "saved" };
  }

  const output = await chooseOutputPath(docId, options);
  if (output === null) return { outcome: "cancelled" };

  const work = new WorkFiles();
  let staged: Step<StagedWork>;
  let cleanupError: ToolError | null;
  try {
    staged = await writeAndReplace(docId, output, pending, formValuesTyped, work);
  } finally {
    cleanupError = await work.deleteAll();
  }
  const result: SaveResult = staged.ok
    ? markSaved(docId, output, pending, staged.value)
    : { outcome: "failed", error: staged.error };
  return cleanupError ? { ...result, cleanupError } : result;
}

/** Runs the steps into work files, then replaces `output` once. */
async function writeAndReplace(
  docId: DocId,
  output: string,
  pending: readonly ClientAnnotation[],
  formValuesTyped: boolean,
  work: WorkFiles,
): Promise<Step<StagedWork>> {
  const staged = await writeSteps(docId, pending, formValuesTyped, work);
  if (!staged.ok || staged.value.file === null) return staged;
  const saved = await commands.saveDocument(staged.value.file, output);
  return saved.status === "ok" ? staged : { ok: false, error: saved.error };
}

/** Plan 119 p1c: typed AcroForm values go first. The annotations then start
 * from the work file that holds them. */
async function writeSteps(
  docId: DocId,
  pending: readonly ClientAnnotation[],
  formValuesTyped: boolean,
  work: WorkFiles,
): Promise<Step<StagedWork>> {
  const staged: StagedWork = { file: null, formValues: null, annotations: null };
  if (formValuesTyped) {
    const forms = await writeFormStep(docId, work);
    if (!forms.ok) return forms;
    staged.formValues = forms.value.values;
    staged.file = forms.value.file;
  } else {
    await warnBeforeAnnotationSave(docId);
  }
  if (pending.length === 0) return { ok: true, value: staged };
  const input = staged.file ?? latestSavedSource(docId);
  const annotations = await writeAnnotationStep(input, pending, work);
  if (!annotations.ok) return annotations;
  return { ok: true, value: { ...staged, ...annotations.value } };
}

async function writeFormStep(
  docId: DocId,
  work: WorkFiles,
): Promise<Step<{ values: FormValues; file: string | null }>> {
  const path = await work.newFile("form");
  if (path.status === "error") return { ok: false, error: path.error };
  const written = await writeFormDraft(docId, latestSavedSource(docId), path.data);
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

async function warnBeforeAnnotationSave(docId: DocId): Promise<void> {
  const fields = await commands.readFormFieldsCmd(latestSavedSource(docId));
  if (fields.status === "ok") warnSignatureFields(fields.data);
}

/**
 * The target now holds the work: the stores change once, here. The form
 * values are marked saved before the document switches to the new copy,
 * so the panel never shows them as unsaved for a moment.
 */
function markSaved(
  docId: DocId,
  output: string,
  pending: readonly ClientAnnotation[],
  staged: StagedWork,
): SaveResult {
  if (staged.formValues) useFormDrafts.getState().markSaved(docId, staged.formValues);
  // Plan 062 T6.2: a successful save is the moment this fill becomes "the last fill".
  if (staged.annotations) usePrefillStore.getState().recordFill(docId, pending);
  if (staged.file !== null) useDocuments.getState().setSavedPath(docId, output);
  if (staged.annotations) keepUnwrittenWork(docId, pending, staged.annotations);
  // Plan 062 T4.3: a successful Uložiť / Uložiť ako makes the autosave
  // record stale. Drop it even if the IPC call fails; the PDF is written.
  void Promise.resolve(commands.autosaveDelete(docId)).catch(() => {});
  // Plan 061 T1 fix wave (F2): this save flushes only the pending
  // annotations and typed form values it just wrote. The `dirty` flag
  // belongs to an in-progress Edit Text draft (`EditTextPanel` sets and
  // clears it) - a save here must not hide that unrelated unsaved work.
  return { outcome: "saved" };
}

/** The file to write: the path of an earlier save, or one the user picks.
 * Null when the user closes the dialog without picking. */
async function chooseOutputPath(
  docId: DocId,
  options: SaveDocumentOptions,
): Promise<string | null> {
  const existingPath = useDocuments.getState().documents.get(docId)?.savedPath ?? null;
  if (!options.forcePrompt && existingPath) return existingPath;
  const sourcePath = existingPath ?? docId;
  const dir = saveDialogDefaultDir(sourcePath, useAppStore.getState().defaultSaveFolder);
  return pickSavePath({
    defaultPath: joinDir(dir, suggestedSaveFileName(docId, existingPath)),
    filters: [{ name: "PDF", extensions: ["pdf"] }],
  });
}

/**
 * Plan 119 p1 and p1b: the save wrote `pending` as it was when the write
 * started. A value added during the write is not in the file, and neither
 * is an edit made during the write. Both stay pending; the edited one now
 * replaces the version the save just wrote. Everything else is cleared.
 */
function keepUnwrittenWork(
  docId: DocId,
  pending: readonly ClientAnnotation[],
  written: readonly (AnnotationRef | null)[],
): void {
  const current = useAnnotations.getState().byDoc[docId] ?? NO_ANNOTATIONS;
  const left = unwrittenWork(current, pending, written);
  const leftIds = new Set(left.map((annotation) => annotation.__clientId));
  useAnnotations.getState().clear(docId);
  historyStore.getState().clear(docId);
  clearAnnotationFieldLinks(docId);
  if (left.length === 0) {
    useFilledFields.getState().clear(docId);
    return;
  }
  useFilledFields.getState().setFilled(docId, (marks) => keepFilledMarks(marks, leftIds));
  useAnnotations.setState((state) => ({ byDoc: { ...state.byDoc, [docId]: left } }));
}

function unwrittenWork(
  current: readonly ClientAnnotation[],
  pending: readonly ClientAnnotation[],
  written: readonly (AnnotationRef | null)[],
): ClientAnnotation[] {
  const writtenIndex = new Map(pending.map((annotation, index) => [annotation.__clientId, index]));
  return current.flatMap((annotation) => {
    const index = writtenIndex.get(annotation.__clientId);
    if (index === undefined) return [annotation];
    if (annotation === pending[index]) return [];
    const ref = written[index];
    if (ref === null || ref === undefined) return [withoutReplaces(annotation)];
    return [{ ...annotation, __replaces: ref }];
  });
}

/** What a tool's write step gives back to `commitToolOutput`. */
export type ToolWriteResult = { status: "ok" } | { status: "error"; error: ToolError };

export type ToolOutputSuffix = ".edited" | ".ocr-edited" | ".organized";

/**
 * Plan 177 A1 (spec 6.8, Safe save): the one save path of Edit Text, OCR and
 * Organize. It asks for the output path (default `<name><suffix>.pdf`), lets
 * `write` put the tool's result into a new file in the app work folder, and
 * commits that file with `saveDocument(work, target)`, which replaces the
 * target atomically. `write` may ask `work` for more work files (Organize
 * stages). After a save, the open tab shows the saved file. Every work file
 * is deleted in every case; a file that stays is `cleanupError`.
 */
export async function commitToolOutput(
  docId: DocId,
  docPath: string,
  suffix: ToolOutputSuffix,
  write: (workPath: string, work: WorkFiles) => Promise<ToolWriteResult>,
): Promise<SaveResult> {
  const dir = saveDialogDefaultDir(docPath, useAppStore.getState().defaultSaveFolder);
  const name = (docPath.split(/[\\/]/).pop() ?? docPath).replace(/\.pdf$/i, "");
  const target = await pickSavePath({
    defaultPath: joinDir(dir, `${name}${suffix}.pdf`),
    filters: [{ name: "PDF", extensions: ["pdf"] }],
  });
  if (!target) return { outcome: "cancelled" };

  const work = new WorkFiles();
  let written: ToolWriteResult;
  let cleanupError: ToolError | null;
  try {
    written = await writeAndCommit(target, suffix.slice(1), write, work);
  } finally {
    cleanupError = await work.deleteAll();
  }
  const result: SaveResult =
    written.status === "ok"
      ? markToolOutputSaved(docId, target)
      : { outcome: "failed", error: written.error };
  return cleanupError ? { ...result, cleanupError } : result;
}

async function writeAndCommit(
  target: string,
  label: string,
  write: (workPath: string, work: WorkFiles) => Promise<ToolWriteResult>,
  work: WorkFiles,
): Promise<ToolWriteResult> {
  const path = await work.newFile(label);
  if (path.status === "error") return path;
  const written = await write(path.data, work);
  if (written.status === "error") return written;
  const saved = await commands.saveDocument(path.data, target);
  return saved.status === "error" ? saved : { status: "ok" };
}

function markToolOutputSaved(docId: DocId, target: string): SaveResult {
  const documents = useDocuments.getState();
  documents.setSavedPath(docId, target);
  documents.markDirty(docId, false);
  return { outcome: "saved" };
}

/** The `detail` values of Rust `SaveError` (util/atomic_write.rs). */
const SAVE_ERROR_DETAILS: readonly string[] = ["file_locked", "disk_full", "access_denied"];

/**
 * The message key of an atomic-save failure: an `io_error` whose detail is
 * `file_locked`, `disk_full` or `access_denied`. Null for any other error,
 * so the caller keeps its own message.
 */
export function saveErrorMessageKey(error: ToolError): string | null {
  if (error.key !== "io_error") return null;
  const detail = (error.data as { detail?: unknown } | null)?.detail;
  return typeof detail === "string" && SAVE_ERROR_DETAILS.includes(detail)
    ? `errors:${detail}`
    : null;
}

/** The translated cause of a failed save: the atomic-save message when it
 * is one (file locked, disk full, access denied), else the error's own. */
export function saveErrorText(error: ToolError): string {
  const key = saveErrorMessageKey(error);
  if (key) return i18n.t(key);
  const data = typeof error.data === "object" && error.data !== null ? error.data : {};
  return i18n.t(`errors:${error.key}`, { ...data, defaultValue: error.key });
}

/** One line for a panel's error slot: "PDF not saved." and the cause. */
export function saveFailureText(error: ToolError): string {
  return `${i18n.t("workspace:save_toast.failed")} ${saveErrorText(error)}`;
}
/** Tells the user that a save failed, and why. For the callers with no
 * error line of their own: the toolbar, the shortcuts, the close guard. */
export function toastSaveFailure(result: SaveResult): void {
  if (result.outcome !== "failed") return;
  toast({
    variant: "destructive",
    title: i18n.t("workspace:save_toast.failed"),
    description: saveErrorText(result.error),
  });
}

/** Plan 119 p1c: the save removed the object `__replaces` names, and wrote
 * nothing in its place (an emptied value). The object number can be given
 * to a later annotation, so the edit must not name it again. */
function withoutReplaces(annotation: ClientAnnotation): ClientAnnotation {
  const { __replaces: _replaces, ...rest } = annotation;
  void _replaces;
  return rest as ClientAnnotation;
}
