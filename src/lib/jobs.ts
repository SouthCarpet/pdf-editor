// Plan 177 A6, controller call 14: a job belongs to the app and not to a page.
// It runs, reports its share and ends with no page on the screen.
import { useJobsStore, type JobNumbers } from "@/stores/jobsStore";
import { listenEvent, type UnlistenFn } from "@/tauri/bridge";
import { commands, type JobProgressEvent } from "@/tauri/commands";
import type { CommandError } from "@/lib/workFiles";

/** What a command of a tool gives back. */
export type ToolAnswer =
  | { status: "ok"; data: { output_paths: string[] } & JobNumbers }
  | { status: "error"; error: CommandError };

/** Puts the shares that Rust sends into the job list. `Layout` starts it once
 * for the whole app. Returns the end of it. */
export function startJobListener(): () => void {
  let isOver = false;
  let stop: UnlistenFn | undefined;
  listenEvent<JobProgressEvent>("job:progress", (event) => useJobsStore.getState().hear(event))
    .then((unlisten) => {
      if (isOver) unlisten();
      else stop = unlisten;
    })
    .catch(() => {
      // Browser-only Vite preview has no Tauri event channel.
    });
  return () => {
    isOver = true;
    stop?.();
  };
}

/**
 * Runs one command as a job of the list. The id exists before the command
 * starts, and `command` passes it on as `job_id`: Rust registers the cancel
 * token and sends `job:progress` under it. The answer of the command ends the
 * job, and the caller gets that answer too.
 */
export async function runJob(
  toolId: string,
  inputPaths: string[],
  command: (jobId: string) => Promise<ToolAnswer>,
): Promise<ToolAnswer> {
  const id = crypto.randomUUID();
  const { start, finish, fail, cancel } = useJobsStore.getState();
  start(id, toolId, inputPaths);
  const answer = await answerOf(() => command(id));
  if (answer.status === "ok") {
    const { output_paths, ...numbers } = answer.data;
    finish(id, output_paths, numbers);
  } else if (answer.error.key === "cancelled") cancel(id);
  else fail(id, answer.error);
  return answer;
}

/** A command that throws has an answer too. */
async function answerOf(command: () => Promise<ToolAnswer>): Promise<ToolAnswer> {
  try {
    return await command();
  } catch (reason) {
    const detail = reason instanceof Error ? reason.message : String(reason);
    return { status: "error", error: { key: "internal", data: { detail } } };
  }
}

/** Asks Rust to stop the job. Its answer says whether it did: the work can be
 * done before the cancel arrives, and some tools finish what they started. */
export async function cancelJob(id: string): Promise<void> {
  useJobsStore.getState().markCancelling(id);
  await commands.cancelJob(id).catch(() => undefined);
}
