import { create } from "zustand";
import type { CommandError } from "@/lib/workFiles";

export type JobStatus = "pending" | "running" | "done" | "error" | "cancelled";

export interface Job {
  id: string;
  toolId: string;
  status: JobStatus;
  /** From 0 to 1, or null when the tool does not know its share. */
  progress: number | null;
  inputPaths: string[];
  outputPaths?: string[];
  /** The error of the command, with every value of its text. */
  error?: CommandError;
  startedAt: number;
  finishedAt?: number;
}

interface JobsState {
  jobs: Map<string, Job>;
  start: (id: string, toolId: string, inputPaths: string[]) => void;
  update: (id: string, patch: Partial<Job>) => void;
  finish: (id: string, outputPaths?: string[]) => void;
  fail: (id: string, error: CommandError) => void;
  cancel: (id: string) => void;
  remove: (id: string) => void;
  clearCompleted: () => void;
}

export const useJobsStore = create<JobsState>((set) => ({
  jobs: new Map(),
  start: (id, toolId, inputPaths) =>
    set((s) => {
      const m = new Map(s.jobs);
      m.set(id, {
        id,
        toolId,
        status: "pending",
        progress: null,
        inputPaths,
        startedAt: Date.now(),
      });
      return { jobs: m };
    }),
  update: (id, patch) =>
    set((s) => {
      const m = new Map(s.jobs);
      const cur = m.get(id);
      if (cur) m.set(id, { ...cur, ...patch });
      return { jobs: m };
    }),
  finish: (id, outputPaths) =>
    set((s) => {
      const m = new Map(s.jobs);
      const cur = m.get(id);
      if (cur)
        m.set(id, {
          ...cur,
          status: "done",
          progress: 1,
          outputPaths,
          finishedAt: Date.now(),
        });
      return { jobs: m };
    }),
  fail: (id, error) =>
    set((s) => {
      const m = new Map(s.jobs);
      const cur = m.get(id);
      if (cur)
        m.set(id, {
          ...cur,
          status: "error",
          error,
          finishedAt: Date.now(),
        });
      return { jobs: m };
    }),
  cancel: (id) =>
    set((s) => {
      const m = new Map(s.jobs);
      const cur = m.get(id);
      if (cur) m.set(id, { ...cur, status: "cancelled", finishedAt: Date.now() });
      return { jobs: m };
    }),
  remove: (id) =>
    set((s) => {
      const m = new Map(s.jobs);
      m.delete(id);
      return { jobs: m };
    }),
  clearCompleted: () =>
    set((s) => {
      const m = new Map<string, Job>();
      for (const [k, v] of s.jobs)
        if (v.status === "running" || v.status === "pending") m.set(k, v);
      return { jobs: m };
    }),
}));
