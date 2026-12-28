import { useEffect, useRef, useState } from "react";
import { useJobsStore } from "@/stores/jobsStore";
import { listenEvent, type UnlistenFn } from "@/tauri/bridge";
import { commands, type JobProgressEvent } from "@/tauri/commands";

/** What a generated command gives back. */
type CommandResult<T> =
  | { status: "ok"; data: T }
  | { status: "error"; error: { key: string; data: unknown } };

// Runs one generated command as a job of the job list:
// - makes the id before the command starts, so its events find the job. The
//   caller passes the id on as `job_id`: Rust registers the cancel token and
//   sends `job:progress` under it
// - puts the events into the jobs store. A share comes only from a tool that
//   counts its pages, files or steps
// - records the outputs, or the key of the error
export function useToolJob(toolId: string) {
  const { start, update, finish, fail, cancel } = useJobsStore();
  const [activeId, setActiveId] = useState<string | null>(null);
  const unlistenRef = useRef<UnlistenFn | null>(null);

  useEffect(() => {
    return () => {
      unlistenRef.current?.();
    };
  }, []);

  async function run(
    command: (jobId: string) => Promise<CommandResult<{ output_paths: string[] }>>,
    inputPaths: string[],
  ): Promise<void> {
    const id = crypto.randomUUID();
    setActiveId(id);
    start(id, toolId, inputPaths);

    unlistenRef.current = await listenEvent<JobProgressEvent>("job:progress", (event) => {
      if (event.job_id !== id) return;
      if (event.type === "started") update(id, { status: "running" });
      else update(id, { status: "running", progress: event.ratio });
    });

    try {
      const result = await command(id);
      if (result.status === "ok") finish(id, result.data.output_paths);
      else if (result.error.key === "cancelled") cancel(id);
      else fail(id, result.error.key ?? "internal", detailOf(result.error.data));
    } catch (error) {
      fail(id, "internal", error instanceof Error ? error.message : String(error));
    } finally {
      setActiveId(null);
      unlistenRef.current?.();
      unlistenRef.current = null;
    }
  }

  async function cancelActive() {
    if (!activeId) return;
    await commands.cancelJob(activeId);
    cancel(activeId);
  }

  return { run, cancelActive, activeId };
}

function detailOf(data: unknown): string | undefined {
  const detail = (data as { detail?: unknown } | null)?.detail;
  return typeof detail === "string" ? detail : undefined;
}
