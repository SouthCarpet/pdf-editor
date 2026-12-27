// Plan 177 A5 part C: the signature that the open "Sign with certificate"
// dialog makes.
import { useEffect, useRef, useState } from "react";
import type { SignOrder } from "@/lib/newCopy";
import { openSigning, type Signing, type SigningState } from "@/lib/signDocument";
import type { DocId } from "@/stores/documentStore";

/** The end of the dialog, or of its tab, cancels a signature that waits. */
export function useSigning(docId: DocId) {
  const [state, setState] = useState<SigningState>({ step: "choosing" });
  const signing = useRef<Signing | null>(null);

  useEffect(() => {
    const opened = openSigning(docId, setState);
    signing.current = opened;
    return () => {
      setState({ step: "choosing" });
      void opened.stop();
    };
  }, [docId]);

  return { state, sign: (order: SignOrder) => void signing.current?.sign(order) };
}
