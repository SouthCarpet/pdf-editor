// Plan 177 A5, controller calls 11 and 29: what the signatures say about the
// file of an open document.
import { useEffect, useState } from "react";
import { commands, type SignatureState } from "@/bindings";
import { useDocuments, type DocId } from "@/stores/documentStore";

export interface SignedFile {
  state: SignatureState;
  /** True for the copy that the edits already changed: the next save goes
   * into it. False for a file that no save replaces. */
  takesEdits: boolean;
}

/** Null while the check runs, and for a file with no signature. A save makes
 * a new version of the file, and the check starts again. */
export function useSignatureState(docId: DocId | null): SignedFile | null {
  const doc = useDocuments((state) =>
    docId === null ? undefined : state.documents.get(docId),
  );
  const path = doc?.savedPath ?? doc?.path;
  const version = [path, doc?.savedRevision, doc?.savedStamp?.modified_ms].join("|");
  const [found, setFound] = useState<{ version: string; state: SignatureState | null }>();

  useEffect(() => {
    if (path === undefined) return;
    let isWanted = true;
    void stateOf(path).then((state) => {
      if (isWanted) setFound({ version, state });
    });
    return () => {
      isWanted = false;
    };
  }, [path, version]);

  if (found?.version !== version || found.state === null) return null;
  const isRight = found.state === "unchanged" || found.state === "added_after";
  return { state: found.state, takesEdits: doc?.savedPath !== undefined && !isRight };
}

/** A file that cannot be read has its own message in the viewer. */
async function stateOf(path: string): Promise<SignatureState | null> {
  try {
    const result = await commands.signatureState(path);
    return result.status === "ok" ? result.data : null;
  } catch {
    return null;
  }
}
