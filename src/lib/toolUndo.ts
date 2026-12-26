// Plan 177 A5: Undo and Redo of a tool that replaced the file of a document.
//
// The tool saved its result, so Undo saves the file as it was before the
// tool, through the same queue. Each step holds one copy: the content of the
// side that the file does not show. Undo and Redo swap the copy and the file.
// The copy has no pending item in it, so a swap changes none of them.
import { commands } from "@/bindings";
import i18n from "@/i18n";
import { toast } from "@/components/ui/toast";
import { workingSource } from "@/lib/documentFiles";
import {
  otherNameFor,
  putFileBack,
  replaceInQueue,
  toastSaveFailure,
  type SaveResult,
  type ToolError,
} from "@/lib/documentSave";
import { runInSaveQueue } from "@/lib/saveQueue";
import type { Step } from "@/lib/saveSteps";
import { useDocuments, type DocId } from "@/stores/documentStore";
import { historyStore, type HistoryEntry } from "@/stores/historyStore";

type Side = "before" | "after";

/** `before` and `after` are the versions of the content on the two sides. */
interface FileStep extends Record<Side, symbol> {
  docId: DocId;
  /** The path of the copy. */
  copy: string;
}

const steps = new Map<HistoryEntry, FileStep>();

/** Every save gives a document a new revision. A swap brings an old content
 * back, so it also brings back the version of that content. */
const versions = new Map<DocId, { revision: number | undefined; version: symbol }>();

function revisionOf(docId: DocId): number | undefined {
  return useDocuments.getState().documents.get(docId)?.savedRevision;
}

function versionOf(docId: DocId): symbol {
  const revision = revisionOf(docId);
  const known = versions.get(docId);
  if (known !== undefined && known.revision === revision) return known.version;
  const version = Symbol(docId);
  versions.set(docId, { revision, version });
  return version;
}

/** What a tool keeps while it runs. */
export interface UndoStart {
  docId: DocId;
  before: symbol;
  copy: string;
}

/** Call it in the save queue, before the tool writes. */
export async function startToolUndo(docId: DocId): Promise<Step<UndoStart>> {
  const made = await commands.makeBaseCopy(workingSource(docId));
  if (made.status === "error") return { ok: false, error: made.error };
  return { ok: true, value: { docId, before: versionOf(docId), copy: made.data.path } };
}

/** The tool did not replace the file. */
export function dropToolUndo({ copy }: UndoStart): Promise<void> {
  return deleteCopy(copy);
}

/** The tool replaced the file: Undo can take its work back. */
export function pushToolUndo({ docId, before, copy }: UndoStart, label: string): void {
  const step: FileStep = { docId, copy, before, after: versionOf(docId) };
  const entry: HistoryEntry = {
    label,
    undo: () => void moveTo(step, "before"),
    redo: () => void moveTo(step, "after"),
  };
  steps.set(entry, step);
  historyStore.getState().push(docId, entry);
}

/** After an Undo the saved file can hold a right signature again. It stays,
 * so Redo writes into the file that the user picks. */
async function moveTo(step: FileStep, side: Side): Promise<void> {
  const move = (picked: string | null) =>
    replaceInQueue(step.docId, () => swap(step, side, picked));
  let result = await move(null);
  const picked = await otherNameFor(step.docId, result);
  if (picked === null) return;
  if (picked !== undefined) result = await move(picked);
  if (isOpen(step.docId)) toastSaveFailure(result, step.docId);
}

async function swap(step: FileStep, side: Side, picked: string | null): Promise<SaveResult> {
  const { docId } = step;
  const version = versionOf(docId);
  // The swap before this one failed, so the file already has this side.
  if (!isOpen(docId) || version === step[side]) return { outcome: "cancelled" };
  if (version !== step[side === "before" ? "after" : "before"]) {
    toast({ variant: "destructive", title: i18n.t("workspace:history.file_changed") });
    return { outcome: "cancelled" };
  }
  const made = await commands.makeBaseCopy(workingSource(docId));
  if (made.status === "error") return failed(made.error);
  const result = await putFileBack(docId, step.copy, picked);
  if (result.outcome !== "saved") {
    await deleteCopy(made.data.path);
    return result;
  }
  versions.set(docId, { revision: revisionOf(docId), version: step[side] });
  const used = step.copy;
  step.copy = made.data.path;
  await deleteCopy(used);
  return result;
}

function failed(error: ToolError): SaveResult {
  return { outcome: "failed", error };
}

function isOpen(docId: DocId): boolean {
  return useDocuments.getState().documents.has(docId);
}

/** A step that left the history needs its copy no more. A swap of it can
 * still run or wait, so the copy goes in the queue, after that swap. */
historyStore.subscribe(({ byDoc }) => {
  for (const [entry, step] of steps) {
    const history = byDoc[step.docId];
    if (history?.undo.includes(entry) || history?.redo.includes(entry)) continue;
    steps.delete(entry);
    void runInSaveQueue(step.docId, () => deleteCopy(step.copy));
  }
});

/** A copy that stays goes at the next start: no record names it. */
async function deleteCopy(path: string): Promise<void> {
  const deleted = await commands.deleteBaseCopy(path);
  if (deleted.status === "error") {
    console.warn("[undo] the copy stays until the next start", deleted.error);
  }
}
