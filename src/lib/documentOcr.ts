// OCR of an open document (plan 177 A4, controller call 13). The result goes
// through `commitToolOutput`: the user picks the file first, the run writes a
// work file, and one atomic replace puts it at the picked path. The tab stays
// and shows the saved file.
//
// The run holds the save queue of the document, because a save would replace
// the file that the run reads. Cancel, a closed tab and a failed page end the
// run before the replace, so the picked file stays as it was.
import { Channel } from "@tauri-apps/api/core";
import {
  commands,
  type OcrOptions,
  type OcrPages,
  type OcrProgress,
  type OcrResult,
} from "@/bindings";
import { fileOnDisk, workingSource } from "@/lib/documentFiles";
import { commitToolOutput, type SaveResult, type ToolWriteResult } from "@/lib/documentSave";
import type { CommandError } from "@/lib/workFiles";
import { useAppStore } from "@/stores/appStore";
import { useDocuments, type DocId } from "@/stores/documentStore";
import { ocrRunOf, useOcrRuns, type OcrState } from "@/stores/ocrRunStore";

/** What the user chose for one run. */
export interface OcrRequest {
  engine: OcrOptions["engine"];
  languages: string[];
  dpi: number;
  psm: number;
  pages: OcrPages;
}

type WriteError = Extract<ToolWriteResult, { status: "error" }>;
type ReadResult = { status: "ok"; data: OcrResult } | WriteError;

const CANCELLED: WriteError = { status: "error", error: { key: "cancelled", data: {} } };

/** One run of OCR on one document. A second request while a run is there
 * does nothing. */
export async function runDocumentOcr(docId: DocId, request: OcrRequest): Promise<void> {
  if (ocrRunOf(docId) || !useDocuments.getState().documents.has(docId)) return;
  const runs = useOcrRuns.getState();
  const jobId = crypto.randomUUID();
  const { pages } = request;
  runs.set(docId, {
    kind: "run",
    jobId,
    pages,
    reading: false,
    progress: null,
    cancelled: false,
  });

  let result: OcrResult | null = null;
  const saved = await commitToolOutput(docId, docId, ".ocr", async (output) => {
    const answer = await readPages(docId, jobId, output, request);
    if (answer.status === "ok") result = answer.data;
    return answer;
  }).catch((reason: unknown) => ({ outcome: "failed" as const, error: internalError(reason) }));
  runs.set(docId, endOfRun(docId, saved, result));
}

/** What the card shows after a run. A cancelled run and a closed document
 * show nothing. */
function endOfRun(
  docId: DocId,
  saved: SaveResult,
  result: OcrResult | null,
): OcrState | undefined {
  if (!useDocuments.getState().documents.has(docId)) return undefined;
  if (saved.outcome === "saved" && result) {
    return { kind: "done", result, outputPath: fileOnDisk(docId) };
  }
  const failed = saved.outcome === "failed" && saved.error.key !== "cancelled";
  return failed ? { kind: "failed", error: saved.error } : undefined;
}

/** Reads the pages into the work file `output`. A run that was cancelled
 * gives an error also when Rust was done before it, so no file is replaced. */
async function readPages(
  docId: DocId,
  jobId: string,
  output: string,
  { engine, languages, dpi, psm, pages }: OcrRequest,
): Promise<ReadResult> {
  if (isCancelled(docId, jobId)) return CANCELLED;
  useOcrRuns.getState().changeRun(docId, jobId, { reading: true });
  const language = languages.join("+");
  useAppStore.getState().setOcrLanguage(language);
  const channel = new Channel<OcrProgress>();
  channel.onmessage = (progress) => {
    useOcrRuns.getState().changeRun(docId, jobId, { progress });
    // Rust knows the job from its first message on. A Cancel before that
    // message found no job, so it is sent again.
    if (isCancelled(docId, jobId)) void commands.cancelJob(jobId);
  };
  const args = {
    input: workingSource(docId),
    output,
    options: {
      engine,
      language,
      dpi,
      psm,
      oem: 3,
      output: "searchable_pdf" as const,
      deskew: true,
      despeckle: false,
      preserve_raster: true,
      pages,
    },
    job_id: jobId,
  };
  const answer = await commands.ocrPdfCmd(args, channel);
  return isCancelled(docId, jobId) ? CANCELLED : answer;
}

function isCancelled(docId: DocId, jobId: string): boolean {
  const run = ocrRunOf(docId);
  return run?.jobId !== jobId || run.cancelled;
}

function internalError(reason: unknown): CommandError {
  const detail = reason instanceof Error ? reason.message : String(reason);
  return { key: "internal", data: { detail } };
}

/** Stops the run of the document. The saves that wait for it go on. */
export function cancelDocumentOcr(docId: DocId): void {
  const run = ocrRunOf(docId);
  if (!run || run.cancelled) return;
  useOcrRuns.getState().changeRun(docId, run.jobId, { cancelled: true });
  if (run.reading) void commands.cancelJob(run.jobId);
}

/** Closes the result card. */
export function dismissOcrResult(docId: DocId): void {
  if (!ocrRunOf(docId)) useOcrRuns.getState().set(docId, undefined);
}

/** Stops the run of each document that closes. The result ends the watch. */
export function stopOcrOfClosedDocuments(): () => void {
  return useDocuments.subscribe((state, before) => {
    if (state.documents === before.documents) return;
    for (const docId of before.documents.keys()) {
      if (state.documents.has(docId)) continue;
      cancelDocumentOcr(docId);
      dismissOcrResult(docId);
    }
  });
}
