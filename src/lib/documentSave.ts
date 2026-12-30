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
// into a work file (`saveSteps.ts`), the target is replaced once with
// `commands.saveDocument` (atomic in Rust), and the stores change only
// after that replace. A failed step or a failed replace leaves the target
// and the stores as they were.
//
// Plan 177 A3 P4: after a timed save (`timedSave.ts`) a manual save starts
// from the base copy, so it writes each pending item once, and then ends
// the timed save.
import { createElement, type JSX } from "react";
import { commands, type AnnotationRef, type FileStamp } from "@/bindings";
import i18n from "@/i18n";
import { toast, ToastAction } from "@/components/ui/toast";
import { useAppStore } from "@/stores/appStore";
import { clearAnnotationFieldLinks } from "@/stores/annotationHistory";
import {
  NO_ANNOTATIONS,
  useAnnotations,
  type ClientAnnotation,
} from "@/stores/annotationsStore";
import { useDocuments, type DocId, type SaveSnapshot } from "@/stores/documentStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { keepFilledMarks } from "@/components/workspace/filledFieldsState";
import { historyStore } from "@/stores/historyStore";
import { usePrefillStore } from "@/stores/prefillStore";
import { fileOnDisk } from "@/lib/documentFiles";
import { sameStamp, stampOf } from "@/lib/fileStamp";
import { typedFormValues } from "@/lib/formDraftSave";
import { workOnSavedFile } from "@/lib/lostBaseCopy";
import { isNewerFile } from "@/lib/fileNews";
import { isKept, mayReplace, ownStamp, pickTarget, wantsOtherName } from "@/lib/pickTarget";
import { deleteRecoveryRecord, syncRecoveryRecord, writeRecoveryRecord } from "@/lib/recoveryRecord";
import { runInSaveQueue } from "@/lib/saveQueue";
import { hasPendingWork, takeSnapshot, timedSaveOf } from "@/lib/saveSnapshot";
import {
  applyAnnotations,
  BASE_COPY_MISSING,
  checkedSource,
  withWorkFiles,
  writeFormStep,
  writeSteps,
  type StagedWork,
  type Step,
} from "@/lib/saveSteps";
import { timedSaveNow } from "@/lib/timedSave";
import { hasUnsavedWork } from "@/lib/unsavedWork";
import { useFormDrafts } from "@/stores/formDraftStore";
import { useOcrRuns } from "@/stores/ocrRunStore";
import type { WorkFiles, CommandError } from "@/lib/workFiles";
import { saveErrorMessageKey, saveErrorText } from "@/lib/saveError";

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

function fileNameOf(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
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
 * failed. `cleanupError` is set when the cleanup of the work files failed
 * (a refusal, or a call that did not answer): `outcome` stays what the save
 * did, and a later app start deletes the files when they are free.
 */
export type SaveResult =
  | { outcome: "failed"; error: ToolError; cleanupError?: ToolError }
  | { outcome: Exclude<SaveOutcome, "failed">; cleanupError?: ToolError };

export interface SaveDocumentOptions {
  /** "Uložiť ako": always ask for a path, even if this document already
   * has one from an earlier save. */
  forcePrompt?: boolean;
}

/**
 * The save queue for a save or a print that the user asked for. A run of OCR
 * can hold the queue for minutes, so its card says that something waits.
 */
function runWhenFree<T>(docId: DocId, task: () => Promise<T>): Promise<T> {
  const { countWaiting } = useOcrRuns.getState();
  countWaiting(docId, 1);
  return runInSaveQueue(docId, () => {
    countWaiting(docId, -1);
    return task();
  });
}

/**
 * Writes a copy with the pending items through the same Rust apply path as
 * Save, without changing the open document, its save path, or pending state.
 * It holds the typed form values too, as the user's file does after a timed
 * save. With no pending work it is still a copy of the source PDF. For Print
 * and for "Save to send".
 */
export function writePendingAnnotationsCopy(
  docId: DocId,
  output: string,
): Promise<PendingCopy> {
  return runWhenFree(docId, async () => {
    const { annotations, formValues } = takeSnapshot(docId);
    return withWorkFiles(async (work): Promise<PendingCopy> => {
      const source = await checkedSource(docId);
      if (!source.ok) return source;
      let input = source.value;
      if (formValues !== null) {
        const forms = await writeFormStep(input, formValues, work);
        if (!forms.ok) return forms;
        input = forms.value.file ?? input;
      }
      return applyAnnotations(input, output, annotations);
    });
  });
}

export type PendingCopy = Step<unknown> & { cleanupError?: CommandError };

export async function saveDocument(
  docId: DocId,
  options: SaveDocumentOptions = {},
): Promise<SaveResult> {
  // After a timed save, "Save as" still writes the pending items.
  const copies = options.forcePrompt === true && timedSaveOf(docId) !== undefined;
  if (!copies && !hasPendingWork(docId)) {
    return { outcome: hasUnsavedWork(docId) ? "nothing-to-save" : "saved" };
  }

  const picked = await pickOutputPath(docId, options.forcePrompt === true, annotatedCopyPath);
  if (picked === "cancelled") return { outcome: "cancelled" };

  return runWhenFree(docId, () => writeDocument(docId, picked));
}

/**
 * The part of a save that runs in the queue. `picked` is the path from the
 * file dialog, or null to write over the last saved file. An earlier save in
 * the queue can take the pending work: then a save over the saved file has
 * nothing to do, and a picked file gets a copy of what that save wrote.
 */
async function writeDocument(docId: DocId, picked: string | null): Promise<SaveResult> {
  if (picked === null && !hasPendingWork(docId)) return { outcome: "saved" };
  const snapshot = takeSnapshot(docId);
  return withWorkFiles(async (work): Promise<SaveResult> => {
    const staged = await writeAndReplace(docId, picked, snapshot, work);
    return staged.ok
      ? markSaved(docId, picked ?? fileOnDisk(docId), snapshot, staged.value)
      : { outcome: "failed", error: staged.error };
  });
}

/** The work of a save after its replace. `stamp` is the one of the target. */
type SavedWork = StagedWork & { stamp: FileStamp | null };

/** Runs the steps into work files, then replaces `output` once. */
async function writeAndReplace(
  docId: DocId,
  picked: string | null,
  snapshot: SaveSnapshot,
  work: WorkFiles,
): Promise<Step<SavedWork>> {
  const start = await saveStart(docId, snapshot, picked);
  if (!start.ok) return start;
  const { source } = start.value;
  const staged = await writeSteps(source, start.value.snapshot, work);
  if (!staged.ok) return staged;
  const output = picked ?? fileOnDisk(docId);
  const file = staged.value.file ?? (output === source ? null : source);
  if (file === null) return { ok: true, value: { ...staged.value, stamp: null } };
  const saved = await replaceFile(docId, file, picked);
  return saved.status === "ok"
    ? { ok: true, value: { ...staged.value, file, stamp: saved.data } }
    : { ok: false, error: saved.error };
}

/** Puts `file` in the place of the saved file, or of the file that the user
 * picked. A picked file that is the saved one is known by its stamp too. */
async function replaceFile(docId: DocId, file: string, picked: string | null) {
  const stamp =
    picked === null
      ? (useDocuments.getState().documents.get(docId)?.savedStamp ?? null)
      : await ownStamp(picked, docId);
  return commands.saveDocument(file, picked ?? fileOnDisk(docId), stamp);
}

/** The file that the save starts from and the work that goes onto it. When
 * the base copy is lost, only "Save as" goes on, from the saved file. */
async function saveStart(
  docId: DocId,
  snapshot: SaveSnapshot,
  picked: string | null,
): Promise<Step<{ source: string; snapshot: SaveSnapshot }>> {
  const source = await checkedSource(docId);
  if (source.ok) return { ok: true, value: { source: source.value, snapshot } };
  const start = picked === null ? null : await workOnSavedFile(docId, snapshot);
  return start ? { ok: true, value: start } : { ok: false, error: BASE_COPY_MISSING };
}

/**
 * The target now holds the work: the stores change once, here. The form
 * values are marked saved before the document switches to the new copy,
 * so the panel never shows them as unsaved for a moment.
 */
function markSaved(
  docId: DocId,
  output: string,
  { annotations: pending }: SaveSnapshot,
  staged: SavedWork,
): SaveResult {
  const timed = timedSaveOf(docId) !== undefined;
  if (staged.formValues) useFormDrafts.getState().markSaved(docId, staged.formValues);
  // Plan 062 T6.2: a successful save is the moment this fill becomes "the last fill".
  if (staged.annotations) usePrefillStore.getState().recordFill(docId, pending);
  // Plan 062 T4.3: a successful Uložiť / Uložiť ako makes the autosave
  // record stale. Drop it even if the IPC call fails; the PDF is written.
  // Before `setSavedPath`, which lets the base copy go that it can name.
  void deleteRecoveryRecord(docId);
  if (staged.file !== null) useDocuments.getState().setSavedPath(docId, output, staged.stamp);
  // After a timed save an empty list was written too: it took the items out.
  if (staged.annotations || timed) keepUnwrittenWork(docId, pending, staged.annotations ?? []);
  // Plan 061 T1 fix wave (F2): this save flushes only the pending
  // annotations and typed form values it just wrote. The `dirty` flag
  // belongs to an in-progress Edit Text draft (`EditTextPanel` sets and
  // clears it) - a save here must not hide that unrelated unsaved work.
  return { outcome: "saved" };
}

/** The path that the user picks. Null when no dialog is needed, because the
 * document has a saved file: the save then writes over the file that is the
 * saved one when its turn comes. When something else wrote a newer file there,
 * or the file holds a right signature (after an Undo of a tool), the user is
 * asked. When the file is gone he picks again and is told why. */
async function pickOutputPath(
  docId: DocId,
  forcePrompt: boolean,
  suggestedPath: (docId: DocId) => string,
): Promise<string | null | "cancelled"> {
  const { savedPath, savedStamp } = useDocuments.getState().documents.get(docId) ?? {};
  if (!forcePrompt && savedPath !== undefined) {
    const stamp = savedStamp ? await stampOf(savedPath) : null;
    if (savedStamp && stamp === null) toast({ title: i18n.t("workspace:save_toast.pick_again") });
    else {
      const answer = await mayReplace(savedPath, docId);
      if (answer === "cancel") return "cancelled";
      // The path says that the user chose to replace this very file.
      const isSame = !savedStamp || sameStamp(stamp, savedStamp);
      if (answer === "replace") return isSame ? null : savedPath;
    }
  }
  const mustStay = await fileMustStay(docId);
  const defaultPath = mustStay ? nextToSavedFile(docId) : suggestedPath(docId);
  return (await pickTarget({ defaultPath, filters: PDF_FILES }, docId)) ?? "cancelled";
}

/** True when a save should not land on the file of the tab. */
async function fileMustStay(docId: DocId): Promise<boolean> {
  const file = useDocuments.getState().documents.get(docId)?.savedPath;
  return file !== undefined && ((await isKept(file, docId)) || (await isNewerFile(file, docId)));
}

const PDF_FILES = [{ name: "PDF", extensions: ["pdf"] }];

function annotatedCopyPath(docId: DocId): string {
  const existingPath = useDocuments.getState().documents.get(docId)?.savedPath;
  return inSaveFolder(docId, existingPath ?? docId.replace(/\.pdf$/i, ".annotated.pdf"));
}

/** A new name for a save whose file must stay. */
function nextToSavedFile(docId: DocId): string {
  return inSaveFolder(docId, fileOnDisk(docId).replace(/\.pdf$/i, "-2.pdf"));
}

/** `path` with its folder changed to the one where the save dialog opens. */
export function inSaveFolder(docId: DocId, path: string): string {
  const dir = saveDialogDefaultDir(fileOnDisk(docId), useAppStore.getState().defaultSaveFolder);
  return joinDir(dir, fileNameOf(path));
}

/**
 * The Save button of the Forms panel. It writes only the typed values, and
 * the pending items stay unsaved. After a timed save it is a full save: the
 * file holds the items, and a save of the values alone would take them out.
 */
export async function saveForms(docId: DocId): Promise<SaveResult> {
  const picked = await pickOutputPath(docId, false, (path) =>
    path.replace(/\.pdf$/i, ".filled.pdf"),
  );
  if (picked === "cancelled") return { outcome: "cancelled" };
  return runWhenFree(docId, () =>
    timedSaveOf(docId) === undefined ? writeForms(docId, picked) : writeDocument(docId, picked),
  );
}

async function writeForms(docId: DocId, picked: string | null): Promise<SaveResult> {
  return withWorkFiles(async (work): Promise<SaveResult> => {
    const written = await writeFormStep(fileOnDisk(docId), typedFormValues(docId), work);
    if (!written.ok) return { outcome: "failed", error: written.error };
    const { file, values } = written.value;
    const saved = file === null ? null : await replaceFile(docId, file, picked);
    if (saved?.status === "error") return { outcome: "failed", error: saved.error };
    // Marked before the document switches to the new copy, so the panel never
    // shows the written values as unsaved for a moment.
    useFormDrafts.getState().markSaved(docId, values);
    const output = picked ?? fileOnDisk(docId);
    if (saved) useDocuments.getState().setSavedPath(docId, output, saved.data);
    return { outcome: "saved" };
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

export type ToolOutputSuffix = ".edited" | ".ocr" | ".ocr-edited" | ".organized" | ".watermark";

/**
 * Plan 177 A1 (spec 6.8, Safe save): the one save path of Edit Text, OCR
 * (the run and the edit of its words), Organize and the watermark. It asks for the output
 * path (default `<name><suffix>.pdf`), lets `write` put the tool's result into a new file in the app work folder, and
 * commits that file with `saveDocument(work, target)`, which replaces the
 * target atomically. `write` may ask `work` for more work files (Organize
 * stages). `write` runs in the save queue, so it reads its input with
 * `workingSource(docId)`. After a save, the open tab shows the saved file.
 * The cleanup of the work files runs in every case, after the tab has moved
 * to the saved file; a cleanup that fails is `cleanupError`.
 *
 * The pending items stay pending, as before plan 177. After a timed save the
 * user's file held them, so a timed save runs at once on the new file.
 */
export async function commitToolOutput(
  docId: DocId,
  docPath: string,
  suffix: ToolOutputSuffix,
  write: (workPath: string, work: WorkFiles) => Promise<ToolWriteResult>,
): Promise<SaveResult> {
  const dir = saveDialogDefaultDir(docPath, useAppStore.getState().defaultSaveFolder);
  const name = fileNameOf(docPath).replace(/\.pdf$/i, "");
  const defaultPath = joinDir(dir, `${name}${suffix}.pdf`);
  const target = await pickTarget({ defaultPath, filters: PDF_FILES }, docId);
  if (!target) return { outcome: "cancelled" };

  return replaceInQueue(docId, () => writeToolOutput(docId, target, suffix, write));
}

/** Runs `replace`, which puts a file without the pending items in place of
 * the user's file, in the save queue. After a timed save the user's file
 * held those items, so a timed save writes them into the new file at once. */
export function replaceInQueue(
  docId: DocId,
  replace: () => Promise<SaveResult>,
): Promise<SaveResult> {
  return runWhenFree(docId, async () => {
    if (timedSaveOf(docId) === undefined) return replace();
    // From the replace of the file to the end of the timed save, the items
    // are in no file. The record keeps them.
    await writeRecoveryRecord(docId);
    const result = await replace();
    if (result.outcome === "saved") await timedSaveNow(docId);
    await syncRecoveryRecord(docId);
    return result;
  });
}

/** Puts the content of `file` into the user's file, or into the file that the
 * user picked, for the Undo of a tool. The caller runs it with
 * `replaceInQueue`. */
export async function putFileBack(
  docId: DocId,
  file: string,
  picked: string | null,
): Promise<SaveResult> {
  const saved = await replaceFile(docId, file, picked);
  if (saved.status === "error") return { outcome: "failed", error: saved.error };
  useDocuments.getState().setSavedPath(docId, picked ?? fileOnDisk(docId), saved.data);
  return { outcome: "saved" };
}

/** The new name when a save was refused because the saved file must stay.
 * Undefined for every other result, null when the user cancels. */
export async function otherNameFor(
  docId: DocId,
  result: SaveResult,
): Promise<string | null | undefined> {
  if (result.outcome !== "failed") return undefined;
  if (saveErrorMessageKey(result.error) !== "errors:signed_file_kept") return undefined;
  if (!(await wantsOtherName(fileOnDisk(docId)))) return null;
  return pickTarget({ defaultPath: nextToSavedFile(docId), filters: PDF_FILES }, docId);
}

async function writeToolOutput(
  docId: DocId,
  target: string,
  suffix: ToolOutputSuffix,
  write: (workPath: string, work: WorkFiles) => Promise<ToolWriteResult>,
): Promise<SaveResult> {
  const source = await checkedSource(docId);
  if (!source.ok) return { outcome: "failed", error: source.error };
  return withWorkFiles(async (work): Promise<SaveResult> => {
    const written = await writeAndCommit(docId, target, suffix.slice(1), write, work);
    return written.ok
      ? markToolOutputSaved(docId, target, written.value)
      : { outcome: "failed", error: written.error };
  });
}

async function writeAndCommit(
  docId: DocId,
  target: string,
  label: string,
  write: (workPath: string, work: WorkFiles) => Promise<ToolWriteResult>,
  work: WorkFiles,
): Promise<Step<FileStamp | null>> {
  const path = await work.newFile(label);
  if (path.status === "error") return { ok: false, error: path.error };
  const written = await write(path.data, work);
  if (written.status === "error") return { ok: false, error: written.error };
  const saved = await replaceFile(docId, path.data, target);
  return saved.status === "ok"
    ? { ok: true, value: saved.data }
    : { ok: false, error: saved.error };
}

function markToolOutputSaved(docId: DocId, target: string, stamp: FileStamp | null): SaveResult {
  const documents = useDocuments.getState();
  documents.setSavedPath(docId, target, stamp);
  documents.markDirty(docId, false);
  return { outcome: "saved" };
}

export { saveErrorMessageKey, saveErrorText };

/** One line for a panel's error slot: "PDF not saved." and the cause. */
export function saveFailureText(error: ToolError): string {
  return `${i18n.t("workspace:save_toast.failed")} ${saveErrorText(error)}`;
}

/** Tells the user that a save failed, and why. For the callers with no
 * error line of their own: the toolbar, the shortcuts, the close guard. */
export function toastSaveFailure(result: SaveResult, docId: DocId): void {
  if (result.outcome !== "failed") return;
  toast({
    variant: "destructive",
    title: i18n.t("workspace:save_toast.failed"),
    description: saveErrorText(result.error),
    action: saveAsAction(docId, result.error),
  });
}

const SAVE_AS_HELPS = ["errors:target_changed", "errors:signed_file_kept"];

/** The "Save As" button of a message whose text sends the user there: the
 * saved file is not the one that the app wrote, it holds a right signature,
 * or the base copy is lost. Undefined for any other error. */
export function saveAsAction(docId: DocId, error: ToolError): JSX.Element | undefined {
  const helps = SAVE_AS_HELPS.includes(saveErrorMessageKey(error) ?? "");
  if (error.key !== BASE_COPY_MISSING.key && !helps) return undefined;
  const label = i18n.t("common:save_as");
  const onClick = () =>
    void saveDocument(docId, { forcePrompt: true }).then((result) =>
      toastSaveFailure(result, docId),
    );
  return createElement(ToastAction, { altText: label, onClick }, label);
}

/** Plan 119 p1c: the save removed the object `__replaces` names, and wrote
 * nothing in its place (an emptied value). The object number can be given
 * to a later annotation, so the edit must not name it again. */
function withoutReplaces(annotation: ClientAnnotation): ClientAnnotation {
  const { __replaces: _replaces, ...rest } = annotation;
  void _replaces;
  return rest as ClientAnnotation;
}
