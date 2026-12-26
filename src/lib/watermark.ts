// Plan 177 A5, controller calls 7 and 19: a stamp of the library on many
// pages. Rust draws it into the pages (`services/stamp_pages.rs`), and the
// result is saved as the result of every other tool.
import { commands, type StampPlace } from "@/bindings";
import { workingSource } from "@/lib/documentFiles";
import { commitToolOutput, type SaveResult, type ToolWriteResult } from "@/lib/documentSave";
import { dropToolUndo, pushToolUndo, startToolUndo, type UndoStart } from "@/lib/toolUndo";
import { useDocuments, type DocId } from "@/stores/documentStore";

export interface Watermark {
  /** The PNG in the library. */
  picture: string;
  place: StampPlace;
  /** From 1. Null means every page. */
  pages: number[] | null;
  /** From 0 to 1. */
  opacity: number;
}

const CANCELLED: ToolWriteResult = { status: "error", error: { key: "cancelled", data: {} } };

export async function putWatermark(docId: DocId, watermark: Watermark): Promise<SaveResult> {
  const started: UndoStart[] = [];
  const result = await commitToolOutput(docId, docId, ".watermark", async (output) => {
    // The document can close while the tool waits for an earlier save.
    if (!isOpen(docId)) return CANCELLED;
    const undo = await startToolUndo(docId);
    if (!undo.ok) return { status: "error", error: undo.error };
    started.push(undo.value);
    return commands.stampPagesCmd({ input: workingSource(docId), output, ...watermark });
  });
  for (const undo of started) {
    if (result.outcome === "saved" && isOpen(docId)) pushToolUndo(undo, "watermark");
    else await dropToolUndo(undo);
  }
  const isCancelled = result.outcome === "failed" && result.error.key === "cancelled";
  return isCancelled ? { ...result, outcome: "cancelled" } : result;
}

function isOpen(docId: DocId): boolean {
  return useDocuments.getState().documents.has(docId);
}
