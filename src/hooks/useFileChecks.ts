import { useEffect } from "react";
import { checkFile } from "@/lib/fileNews";
import { useDocuments } from "@/stores/documentStore";
import { isEnded, useJobsStore } from "@/stores/jobsStore";

function checkFiles(): void {
  for (const docId of useDocuments.getState().documents.keys()) void checkFile(docId);
}

function endedJobs(): number {
  return [...useJobsStore.getState().jobs.values()].filter(isEnded).length;
}

/** Plan 177 A6, controller call 33: looks at the files of the open documents
 * when the window gets the focus and when a job of the app ends. The loader of
 * the viewer and the saves look for themselves. */
export function useFileChecks(): void {
  useEffect(() => {
    window.addEventListener("focus", checkFiles);
    let ended = endedJobs();
    const stopJobs = useJobsStore.subscribe(() => {
      const now = endedJobs();
      if (now !== ended) checkFiles();
      ended = now;
    });
    return () => {
      window.removeEventListener("focus", checkFiles);
      stopJobs();
    };
  }, []);
}
