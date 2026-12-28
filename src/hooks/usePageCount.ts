import { useEffect, useState } from "react";
import { commands } from "@/bindings";

/** The number of pages of the file at `path`, for a message beside a field.
 * Undefined while nobody knows it, also for a file that does not open: the run
 * says what is wrong with such a file. */
export function usePageCount(path: string | null): number | undefined {
  const [answer, setAnswer] = useState<{ path: string; count: number } | null>(null);

  useEffect(() => {
    if (path === null) return;
    let stale = false;
    void commands.pageCountCmd(path).then(
      (result) => {
        if (!stale && result.status === "ok") setAnswer({ path, count: result.data });
      },
      () => undefined,
    );
    return () => {
      stale = true;
    };
  }, [path]);

  return answer !== null && answer.path === path ? answer.count : undefined;
}
