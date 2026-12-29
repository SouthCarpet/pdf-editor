import { create } from "zustand";
import type { JobProgressEvent } from "@/bindings";
import type { CommandError } from "@/lib/workFiles";

/** `cancelling`: the user cancelled, and Rust has not answered yet. The work
 * can still be done before the cancel arrives, so the answer decides. */
export type JobStatus = "pending" | "running" | "cancelling" | "done" | "error" | "cancelled";

/** What some tools say about their result, next to its files. */
export interface JobNumbers {
  before_bytes?: number;
  after_bytes?: number;
  ocr_pages?: number;
}

export interface Job {
  id: string;
  toolId: string;
  status: JobStatus;
  /** From 0 to 1, or null when the tool does not know its share. */
  progress: number | null;
  inputPaths: string[];
  outputPaths?: string[];
  numbers?: JobNumbers;
  /** The error of the command, with every value of its text. */
  error?: CommandError;
  startedAt: number;
  finishedAt?: number;
}

/** The jobs of this run of the app, the first one first. No job leaves. */
interface JobsState {
  jobs: Map<string, Job>;
  start: (id: string, toolId: string, inputPaths: string[]) => void;
  hear: (event: JobProgressEvent) => void;
  markCancelling: (id: string) => void;
  finish: (id: string, outputPaths: string[], numbers?: JobNumbers) => void;
  fail: (id: string, error: CommandError) => void;
  cancel: (id: string) => void;
}

export function isEnded(job: Job): boolean {
  return job.finishedAt !== undefined;
}

export const useJobsStore = create<JobsState>((set) => {
  /** A job that ended stays as it is: a late event or answer changes nothing. */
  const change = (id: string, patch: (job: Job) => Partial<Job>) =>
    set((state) => {
      const job = state.jobs.get(id);
      if (job === undefined || isEnded(job)) return state;
      return { jobs: new Map(state.jobs).set(id, { ...job, ...patch(job) }) };
    });
  const end = (id: string, patch: Partial<Job>) =>
    change(id, () => ({ ...patch, finishedAt: Date.now() }));

  return {
    jobs: new Map(),
    start: (id, toolId, inputPaths) =>
      set(({ jobs }) => ({
        jobs: new Map(jobs).set(id, {
          id,
          toolId,
          status: "pending",
          progress: null,
          inputPaths,
          startedAt: Date.now(),
        }),
      })),
    hear: (event) =>
      change(event.job_id, ({ status, progress }) => ({
        status: status === "cancelling" ? status : "running",
        progress: event.type === "progress" ? event.ratio : progress,
      })),
    markCancelling: (id) => change(id, () => ({ status: "cancelling" })),
    finish: (id, outputPaths, numbers) =>
      end(id, { status: "done", progress: 1, outputPaths, numbers }),
    fail: (id, error) => end(id, { status: "error", error }),
    cancel: (id) => end(id, { status: "cancelled" }),
  };
});
