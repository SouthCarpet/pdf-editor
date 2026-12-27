// Plan 177 A5 part F: the copy that the open "Save to send" dialog makes.
import { useEffect, useRef, useState } from "react";
import type { FlattenReport } from "@/bindings";
import { startFlatCopy, type FlatCopyRun, type FlatCopyState } from "@/lib/flatCopy";
import type { SignOrder } from "@/lib/newCopy";
import type { DocId } from "@/stores/documentStore";

const START: FlatCopyState = { step: "making", stage: "reading" };

/** Makes the copy when the dialog opens, and again when a wish changes. The
 * end of the dialog cancels the run and deletes its work files. */
export function useFlatCopy(docId: DocId, withoutNotes: boolean, signatureMayGo: boolean) {
  const [state, setState] = useState(START);
  /** The list of the last copy that was made. */
  const [lastReport, setLastReport] = useState<FlattenReport | null>(null);
  const run = useRef<FlatCopyRun | null>(null);

  useEffect(() => {
    const started = startFlatCopy(docId, { withoutNotes, signatureMayGo }, (next) => {
      setState(next);
      if (next.step === "ready") setLastReport(next.report);
    });
    run.current = started;
    return () => {
      setState(START);
      void started.stop();
    };
  }, [docId, withoutNotes, signatureMayGo]);

  return {
    state,
    lastReport,
    save: (order: SignOrder | null) => void run.current?.save(order),
  };
}
