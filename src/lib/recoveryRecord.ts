// The recovery record of a document (plan 062 T4.3): the pending work in the
// database of the app, for a crash. `components/workspace/autosave.ts` writes
// it at most every 10 seconds and restores it.
//
// Plan 177 A3 P4: the pending items belong to one exact file. The record
// names the saved file, its stamp and the base copy, so a restore never puts
// the items onto a file that already holds them. The writes and deletes of
// one record run one after another: a late write never brings back a record
// that a save deleted, and a base copy goes only after the record that
// names it.
import { commands, type FileStamp } from "@/bindings";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import { useDocuments, type DocId, type TimedSave } from "@/stores/documentStore";
import {
  dirtyFormDraft,
  NO_FORM_DRAFT,
  useFormDrafts,
  type DirtyFormDraft,
} from "@/stores/formDraftStore";
import { filledMarksFor } from "@/stores/filledFieldsStore";
import type { FilledFieldsState } from "@/components/workspace/filledFieldsState";
import { sameStamp, stampOf } from "@/lib/fileStamp";
import { createDocumentQueue } from "@/lib/saveQueue";
import { hasPendingWork, takeSnapshot, timedSaveOf } from "@/lib/saveSnapshot";

export const AUTOSAVE_VERSION = 1;

export interface SerializedFilledMarks {
  key: string;
  ids: string[];
  fieldIdByClientId: Record<string, string>;
}

/** The files that the pending items belong to. A field that is absent was
 * not known; `null` is a field that was there and cannot be read. */
export interface RecordFiles {
  savedPath?: string | null;
  /** The stamp of `savedPath` after the last save of the app. */
  stamp?: FileStamp | null;
  /** The base copy, when a timed save wrote into `savedPath`. */
  basePath?: string | null;
  /** The time of that timed save. */
  timedAt?: number;
}

export interface AutosaveRecord extends RecordFiles {
  v: typeof AUTOSAVE_VERSION;
  savedAt: number;
  annotations: ClientAnnotation[];
  filledMarks: SerializedFilledMarks;
  /** Plan 119 p1c: AcroForm values typed and not yet saved. Absent in a
   * record written before this field existed, and when nothing is typed. */
  formDraft?: DirtyFormDraft;
}

export function serializeFilledMarks(state: FilledFieldsState): SerializedFilledMarks {
  return {
    key: state.key,
    ids: [...state.ids],
    fieldIdByClientId: { ...state.fieldIdByClientId },
  };
}

export function deserializeFilledMarks(marks: SerializedFilledMarks): FilledFieldsState {
  return {
    key: marks.key,
    ids: new Set(marks.ids),
    fieldIdByClientId: { ...marks.fieldIdByClientId },
  };
}

export function serializePendingState(
  annotations: ClientAnnotation[],
  filledMarks: SerializedFilledMarks,
  savedAt: number,
  formDraft?: DirtyFormDraft,
): AutosaveRecord {
  const record: AutosaveRecord = { v: AUTOSAVE_VERSION, savedAt, annotations, filledMarks };
  if (formDraft !== undefined && Object.keys(formDraft.values).length > 0) {
    record.formDraft = formDraft;
  }
  return record;
}

export function parseAutosaveRecord(json: string): AutosaveRecord | null {
  let parsed: unknown;
  try {
    parsed = JSON.parse(json);
  } catch {
    return null;
  }
  return parseStoredRecord(parsed);
}

function parseStoredRecord(value: unknown): AutosaveRecord | null {
  if (!isPlainObject(value)) return null;
  const obj = value;
  if (obj.v !== AUTOSAVE_VERSION) return null;
  if (typeof obj.savedAt !== "number" || !Number.isFinite(obj.savedAt)) return null;
  if (!Array.isArray(obj.annotations)) return null;
  if (!obj.annotations.every(isClientAnnotation)) return null;
  const marks = parseFilledMarks(obj.filledMarks);
  if (marks === null) return null;
  const formDraft = obj.formDraft === undefined ? undefined : parseFormDraft(obj.formDraft);
  if (formDraft === null) return null;
  const record = serializePendingState(obj.annotations, marks, obj.savedAt, formDraft);
  return { ...record, ...parseRecordFiles(obj) };
}

/** A broken field never hides the pending items: it becomes `null`, and
 * `restorePlan` decides what is safe without it. */
function parseRecordFiles(obj: Record<string, unknown>): RecordFiles {
  const files: RecordFiles = {};
  if (obj.savedPath !== undefined) files.savedPath = nonEmptyText(obj.savedPath);
  if (obj.stamp !== undefined) files.stamp = isFileStamp(obj.stamp) ? obj.stamp : null;
  if (obj.basePath !== undefined) files.basePath = nonEmptyText(obj.basePath);
  if (typeof obj.timedAt === "number" && Number.isFinite(obj.timedAt)) files.timedAt = obj.timedAt;
  return files;
}

function nonEmptyText(value: unknown): string | null {
  return typeof value === "string" && value !== "" ? value : null;
}

function isFileStamp(value: unknown): value is FileStamp {
  return (
    isPlainObject(value) &&
    typeof value.size_bytes === "number" &&
    typeof value.modified_ms === "number"
  );
}

/** Null when the stored draft is malformed: the whole record is then
 * refused, like a malformed annotation. */
function parseFormDraft(value: unknown): DirtyFormDraft | null {
  if (!isPlainObject(value) || !isPlainObject(value.values) || !isPlainObject(value.places)) {
    return null;
  }
  const { values, places } = value;
  if (!Object.values(values).every((entry) => entry === null || typeof entry === "string")) {
    return null;
  }
  if (!Object.values(places).every(isFormPlace)) return null;
  return { values: values as DirtyFormDraft["values"], places: places as DirtyFormDraft["places"] };
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isFormPlace(value: unknown): boolean {
  return (
    isPlainObject(value) &&
    typeof value.kind === "string" &&
    isFieldBox(value) &&
    (value.boxes === undefined || (Array.isArray(value.boxes) && value.boxes.every(isFieldBox)))
  );
}

function isFieldBox(value: unknown): boolean {
  return (
    isPlainObject(value) &&
    (value.page_index === null || typeof value.page_index === "number") &&
    Array.isArray(value.rect)
  );
}

function isClientAnnotation(value: unknown): value is ClientAnnotation {
  if (typeof value !== "object" || value === null) return false;
  const row = value as { __clientId?: unknown; type?: unknown };
  return typeof row.__clientId === "string" && typeof row.type === "string";
}

function parseFilledMarks(value: unknown): SerializedFilledMarks | null {
  if (!isPlainObject(value)) return null;
  const row = value;
  if (typeof row.key !== "string") return null;
  if (!Array.isArray(row.ids) || !row.ids.every((id) => typeof id === "string")) return null;
  if (typeof row.fieldIdByClientId !== "object" || row.fieldIdByClientId === null) return null;
  const fieldIdByClientId: Record<string, string> = {};
  for (const [clientId, fieldId] of Object.entries(
    row.fieldIdByClientId as Record<string, unknown>,
  )) {
    if (typeof fieldId !== "string") return null;
    fieldIdByClientId[clientId] = fieldId;
  }
  return { key: row.key, ids: row.ids, fieldIdByClientId };
}

/** True when a crash now would lose work. After a timed save the filled
 * marks stay with their pending items, so they do not count by themselves. */
export function hasPendingFills(docPath: string): boolean {
  if (hasPendingWork(docPath)) return true;
  return timedSaveOf(docPath) === undefined && filledMarksFor(docPath).ids.size > 0;
}

function recordFiles(docId: DocId): RecordFiles {
  const doc = useDocuments.getState().documents.get(docId);
  const files: RecordFiles = {};
  if (doc?.savedPath !== undefined) {
    files.savedPath = doc.savedPath;
    files.stamp = doc.savedStamp ?? null;
  }
  if (doc?.timedSave !== undefined) {
    files.basePath = doc.timedSave.basePath;
    if (doc.timedSave.savedAt !== null) files.timedAt = doc.timedSave.savedAt;
  }
  return files;
}

function currentRecord(docId: DocId, now: number): AutosaveRecord {
  const record = serializePendingState(
    [...takeSnapshot(docId).annotations],
    serializeFilledMarks(filledMarksFor(docId)),
    now,
    dirtyFormDraft(useFormDrafts.getState().byDoc[docId] ?? NO_FORM_DRAFT),
  );
  return { ...record, ...recordFiles(docId) };
}

const runInRecordQueue = createDocumentQueue();

/** Writes the record as the document is now. False when the database did
 * not take it. */
async function writeRecord(docId: DocId): Promise<boolean> {
  try {
    const json = JSON.stringify(currentRecord(docId, Date.now()));
    return (await commands.autosavePut(docId, json)).status === "ok";
  } catch {
    return false;
  }
}

async function removeRecord(docId: DocId): Promise<boolean> {
  try {
    return (await commands.autosaveDelete(docId)).status === "ok";
  } catch {
    return false;
  }
}

/** Writes the record when the document still has unsaved work at its turn. */
export function putRecoveryRecord(docId: DocId): Promise<boolean> {
  return runInRecordQueue(docId, async () => hasPendingFills(docId) && writeRecord(docId));
}

/** Writes the record also when the user's file holds all the work: a save
 * is about to replace that file, and a crash during it must lose nothing.
 * The caller calls `syncRecoveryRecord` after that save. */
export function writeRecoveryRecord(docId: DocId): Promise<boolean> {
  return runInRecordQueue(docId, () => writeRecord(docId));
}

export function deleteRecoveryRecord(docId: DocId): Promise<boolean> {
  return runInRecordQueue(docId, () => removeRecord(docId));
}

/** Makes the record agree with the document: written when there is unsaved
 * work, deleted when there is none. */
function syncRecord(docId: DocId): Promise<boolean> {
  return hasPendingFills(docId) ? writeRecord(docId) : removeRecord(docId);
}

export function syncRecoveryRecord(docId: DocId): Promise<boolean> {
  return runInRecordQueue(docId, () => syncRecord(docId));
}

/**
 * Deletes a base copy that the document does not use any more. The record
 * can still name it, so the record comes first. A copy that stays goes at
 * the next start of the app.
 */
export function deleteUnusedBaseCopy(docId: DocId, basePath: string): Promise<void> {
  return runInRecordQueue(docId, async () => {
    if (!(await syncRecord(docId))) return;
    const deleted = await commands.deleteBaseCopy(basePath);
    if (deleted.status === "error") {
      console.warn("[save] the base copy stays until the next start", deleted.error);
    }
  });
}

/**
 * What a restore does with the files of a document.
 * - "original": the items go onto the opened file, as before plan 177.
 * - "files": the tab shows the base copy, the saved file, or both again.
 * - "blocked": no file is left that the items can go onto safely.
 */
export type RestorePlan =
  | { kind: "original" }
  | { kind: "files"; saved?: { path: string; stamp: FileStamp }; timedSave?: TimedSave }
  | { kind: "blocked" };

export async function restorePlan(record: AutosaveRecord): Promise<RestorePlan> {
  const saved = await unchangedSavedFile(record);
  if (record.basePath !== undefined) return planWithBase(record, saved);
  if (saved) return { kind: "files", saved };
  // The saved file is not the one that the items belong to. An item that
  // replaces a saved one names an object of that file, and the same number
  // is another object in any other file.
  const namesSavedFile = record.savedPath !== undefined || record.stamp !== undefined;
  const replaces = record.annotations.some((item) => item.__replaces !== undefined);
  return { kind: namesSavedFile && replaces ? "blocked" : "original" };
}

async function unchangedSavedFile({ savedPath, stamp }: AutosaveRecord) {
  if (!savedPath || !stamp) return undefined;
  return sameStamp(await stampOf(savedPath), stamp) ? { path: savedPath, stamp } : undefined;
}

/** The saved file can hold the items already, so they go onto the base copy
 * or nowhere. When the saved file changed, it is not named again, and the
 * next save asks for a path. */
async function planWithBase(
  { basePath, timedAt }: AutosaveRecord,
  saved: { path: string; stamp: FileStamp } | undefined,
): Promise<RestorePlan> {
  const baseStamp = basePath ? await stampOf(basePath) : null;
  if (!basePath || !baseStamp) return { kind: "blocked" };
  const savedAt = saved ? (timedAt ?? null) : null;
  return { kind: "files", saved, timedSave: { basePath, baseStamp, written: null, savedAt } };
}
