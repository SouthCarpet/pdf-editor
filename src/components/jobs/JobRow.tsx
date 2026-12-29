import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { saveErrorText } from "@/lib/saveError";
import type { Job, JobStatus } from "@/stores/jobsStore";
import { useJobTexts } from "./jobTexts";

// State is a mark shape plus a word, never colour alone (R28): half square
// running, full square done, square with a danger centre failed, empty square
// cancelled. A running job shows a determinate k-progress bar, not a spinner,
// and only when the tool counts its pages, files or steps.
const MARK_CLASS: Record<JobStatus, string> = {
  pending: "k-mark",
  running: "k-mark k-mark--half",
  cancelling: "k-mark k-mark--half",
  done: "k-mark k-mark--full",
  error: "k-mark k-mark--error",
  cancelled: "k-mark",
};

/** One job: its tool, its files, its state and its share. */
export function JobRow({ job }: { job: Job }) {
  const { t } = useTranslation();
  const { tool, files, status } = useJobTexts()(job);
  return (
    <li className="flex items-start gap-3 border-b border-[var(--color-border)] py-3">
      <span className={`${MARK_CLASS[job.status]} mt-1.5`} aria-hidden="true" />
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline justify-between gap-3">
          <span className="truncate font-semibold">{tool}</span>
          <span className="k-caption shrink-0">{status}</span>
        </div>
        <div className="k-caption truncate" title={job.inputPaths.join("\n")}>
          {files}
        </div>
        {job.status === "running" && job.progress !== null && (
          <div
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(job.progress * 100)}
            aria-label={t("common:progress_list.label", { tool })}
            className="k-progress mt-2"
          >
            <span className="k-progress-fill" style={{ "--k-value": job.progress } as CSSProperties} />
          </div>
        )}
        {job.status === "error" && job.error && (
          <div className="mt-1 text-sm">{saveErrorText(job.error)}</div>
        )}
      </div>
    </li>
  );
}
