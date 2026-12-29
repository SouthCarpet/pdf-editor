import { runJob, type ToolAnswer } from "@/lib/jobs";
import { isEnded, useJobsStore, type Job } from "@/stores/jobsStore";

/** The jobs of one tool for its page. The state comes from the store, so a page
 * that the user opens again finds the job that still runs. */
export function useToolJob(toolId: string) {
  const last = useJobsStore((state) => lastJob(state.jobs, (job) => job.toolId === toolId));
  const isRunning = useJobsStore(
    (state) => lastJob(state.jobs, (job) => job.toolId === toolId && !isEnded(job)) !== undefined,
  );

  return {
    /** The newest job of the tool, also one that ended. */
    last,
    isRunning,
    run: (command: (jobId: string) => Promise<ToolAnswer>, inputPaths: string[]) =>
      runJob(toolId, inputPaths, command),
  };
}

function lastJob(jobs: ReadonlyMap<string, Job>, isWanted: (job: Job) => boolean): Job | undefined {
  return Array.from(jobs.values()).findLast(isWanted);
}
