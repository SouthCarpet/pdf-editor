import { useTranslation } from "react-i18next";
import { useJobsStore } from "@/stores/jobsStore";
import { JobRow } from "./jobs/JobRow";

/** The jobs of one tool page in this run of the app, the newest one first.
 * `tools` has two ids for Convert, whose directions share one list. */
export function ProgressList({ tools }: { tools: readonly string[] }) {
  const { t } = useTranslation("tools");
  // Select the stable Map snapshot. A new array from the selector is a new
  // snapshot for every read, and React then draws without an end.
  const jobsById = useJobsStore((state) => state.jobs);
  const jobs = Array.from(jobsById.values()).filter((job) => tools.includes(job.toolId));
  if (jobs.length === 0) return null;
  return (
    <ul
      aria-live="polite"
      aria-label={t("progress.list_label")}
      className="border-t border-[var(--color-border)]"
    >
      {jobs.reverse().map((job) => (
        <JobRow key={job.id} job={job} />
      ))}
    </ul>
  );
}
