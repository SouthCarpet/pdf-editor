import { useEffect, useRef, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { cancelJob } from "@/lib/jobs";
import { saveErrorText } from "@/lib/saveError";
import { Button } from "@/components/ui/button";
import { isEnded, type Job, type JobStatus } from "@/stores/jobsStore";
import { JobResult } from "./JobResult";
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

interface JobRowProps {
  job: Job;
  /** After "Open result" showed the document. */
  onOpened?: () => void;
}

/** One job: its tool, its files, its state and what the user can do with it. */
export function JobRow({ job, onOpened }: JobRowProps) {
  const texts = useJobTexts()(job);
  const row = useFocusAtEnd(job);
  return (
    <li
      ref={row}
      tabIndex={-1}
      className="flex items-start gap-3 border-b border-[var(--color-border)] py-3 last:border-b-0"
    >
      <span className={`${MARK_CLASS[job.status]} mt-1.5`} aria-hidden="true" />
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline justify-between gap-3">
          <span className="truncate font-semibold">{texts.tool}</span>
          <span className="k-caption shrink-0 tabular-nums">{texts.status}</span>
        </div>
        <div className="k-caption truncate" title={job.inputPaths.join("\n")}>
          {texts.files}
        </div>
        <JobShare job={job} tool={texts.tool} />
        {job.error && <p className="mt-1 text-sm">{saveErrorText(job.error)}</p>}
        {!isEnded(job) && <JobCancel job={job} name={texts.name} />}
        <JobResult paths={job.outputPaths ?? []} name={texts.name} onOpened={onOpened} />
      </div>
    </li>
  );
}

function JobShare({ job, tool }: { job: Job; tool: string }) {
  const { t } = useTranslation("common");
  if (job.status !== "running" || job.progress === null) return null;
  return (
    <div
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(job.progress * 100)}
      aria-label={t("progress_list.label", { tool })}
      className="k-progress mt-2"
    >
      <span className="k-progress-fill" style={{ "--k-value": job.progress } as CSSProperties} />
    </div>
  );
}

/** Stays in its place, with the focus, until Rust answers. */
function JobCancel({ job, name }: { job: Job; name: string }) {
  const { t } = useTranslation("common");
  const isWaiting = job.status === "cancelling";
  return (
    <Button
      variant="outline"
      size="sm"
      className={isWaiting ? "is-disabled mt-2" : "mt-2"}
      aria-label={t("jobs.action_label", { action: t("cancel"), name })}
      aria-disabled={isWaiting}
      onClick={() => {
        if (!isWaiting) void cancelJob(job.id);
      }}
    >
      {t("cancel")}
    </Button>
  );
}

/** "Cancel" goes when the job ends, and the focus goes with it. The first
 * button of the result takes the focus then, or the row when it has none. */
function useFocusAtEnd(job: Job) {
  const row = useRef<HTMLLIElement>(null);
  const hasEnded = isEnded(job);
  const hadEnded = useRef(hasEnded);
  useEffect(() => {
    const endsNow = hasEnded && !hadEnded.current;
    hadEnded.current = hasEnded;
    if (!endsNow || document.activeElement !== document.body) return;
    (row.current?.querySelector("button") ?? row.current)?.focus();
  }, [hasEnded]);
  return row;
}
