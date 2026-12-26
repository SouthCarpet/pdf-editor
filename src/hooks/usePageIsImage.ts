// Plan 177 A4, controller call 11: "this page is an image" is a fact of one
// page, not of the document. Rust reads what the page draws.
import { useEffect, useState } from "react";
import { commands } from "@/bindings";
import { useShownFile } from "@/hooks/useShownFile";
import { workingSource } from "@/lib/documentFiles";

/** True for a page (from 0) that OCR can give a text layer. Null while Rust
 * has not answered: that is no "no". A check that ends with an error is one. */
export function usePageIsImage(docPath: string, pageIndex: number): boolean | null {
  const { source, revision } = useShownFile(docPath);
  const key = `${source}\u0000${revision}\u0000${pageIndex}`;
  const [answer, setAnswer] = useState({ key: "", isImage: false });

  useEffect(() => {
    if (docPath === "") return;
    let stale = false;
    const take = (isImage: boolean) => {
      if (!stale) setAnswer({ key, isImage });
    };
    void commands.pageIsImageCmd(workingSource(docPath), pageIndex).then(
      (result) => take(result.status === "ok" && result.data === true),
      () => take(false),
    );
    return () => {
      stale = true;
    };
  }, [docPath, pageIndex, key]);

  return answer.key === key ? answer.isImage : null;
}
