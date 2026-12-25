// Plan 177 A4, controller call 11: "this page is an image" is a fact of one
// page, not of the document. Rust reads what the page draws.
import { useEffect, useState } from "react";
import { commands } from "@/bindings";
import { useShownFile } from "@/hooks/useShownFile";
import { workingSource } from "@/lib/documentFiles";

/** True for a page (from 0) that OCR can give a text layer. False too while
 * Rust has not answered, and after an error. */
export function usePageIsImage(docPath: string, pageIndex: number): boolean {
  const { source, revision } = useShownFile(docPath);
  const key = `${source}\u0000${revision}\u0000${pageIndex}`;
  const [answer, setAnswer] = useState({ key: "", isImage: false });

  useEffect(() => {
    if (docPath === "") return;
    let stale = false;
    void commands.pageIsImageCmd(workingSource(docPath), pageIndex).then((result) => {
      if (!stale) setAnswer({ key, isImage: result.status === "ok" && result.data === true });
    });
    return () => {
      stale = true;
    };
  }, [docPath, pageIndex, key]);

  return answer.key === key && answer.isImage;
}
