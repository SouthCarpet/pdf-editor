// The run of OCR of one open document for its panels and its card. The run
// itself is in `lib/documentOcr.ts`.
import { useCallback } from "react";
import {
  cancelDocumentOcr,
  dismissOcrResult,
  runDocumentOcr,
  type OcrRequest,
} from "@/lib/documentOcr";
import { useOcrRuns } from "@/stores/ocrRunStore";

export function useDocumentOcr(docId: string) {
  const state = useOcrRuns((s) => s.byDoc[docId]);
  const saveWaits = useOcrRuns((s) => (s.waitingSaves[docId] ?? 0) > 0);
  const run = useCallback((request: OcrRequest) => void runDocumentOcr(docId, request), [docId]);
  const cancel = useCallback(() => cancelDocumentOcr(docId), [docId]);
  const dismiss = useCallback(() => dismissOcrResult(docId), [docId]);
  return { state, saveWaits, isRunning: state?.kind === "run", run, cancel, dismiss };
}
