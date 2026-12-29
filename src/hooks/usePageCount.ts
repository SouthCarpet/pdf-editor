import { useEffect, useState } from "react";
import { commands } from "@/bindings";

/** The number of pages of the file at `path`, for a message beside a field.
 * Undefined while nobody knows it, also for a file that does not open: the run
 * says what is wrong with such a file. Another `version` reads it again. */
export function usePageCount(path: string | null, version: string): number | undefined {
  const [answer, setAnswer] = useState<{ version: string; count: number } | null>(null);

  useEffect(() => {
    if (path === null) return;
    let stale = false;
    void commands.pageCountCmd(path).then(
      (result) => {
        if (!stale && result.status === "ok") setAnswer({ version, count: result.data });
      },
      () => undefined,
    );
    return () => {
      stale = true;
    };
  }, [path, version]);

  return path !== null && answer?.version === version ? answer.count : undefined;
}
