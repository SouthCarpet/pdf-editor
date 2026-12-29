import { useRef, useState } from "react";
import { ListChecks } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { isEnded, useJobsStore, type Job } from "@/stores/jobsStore";
import { JobRow } from "./JobRow";
import { useJobTexts } from "./jobTexts";

const TITLE_ID = "job-overview-title";

/** The jobs of all tools in the top bar (plan 177 A6, controller call 14). The
 * panel only shows them: closing it stops nothing. */
export function JobOverview() {
  const { t } = useTranslation("common");
  const jobsById = useJobsStore((state) => state.jobs);
  const jobs = Array.from(jobsById.values());
  const ended = jobs.filter(isEnded).length;
  const running = jobs.length - ended;
  const [isOpen, setOpen] = useState(false);
  const [seen, setSeen] = useState(0);
  const hasNews = !isOpen && ended > seen;
  const content = useRef<HTMLDivElement>(null);

  // What ends while the panel is open is seen too.
  const change = (next: boolean) => {
    setOpen(next);
    setSeen(ended);
  };
  const name = [
    t("jobs.button"),
    running > 0 && t("jobs.running", { count: running }),
    hasNews && t("jobs.news"),
  ]
    .filter(Boolean)
    .join(", ");

  return (
    <Popover open={isOpen} onOpenChange={change}>
      <PopoverTrigger asChild>
        <Button variant="ghost" size="icon" className="relative" aria-label={name} title={name}>
          <ListChecks className="h-4 w-4" aria-hidden="true" />
          {/* Both marks lie over the corner, so they move nothing. */}
          {running > 0 && (
            <span
              aria-hidden="true"
              className="absolute -right-1 -top-0.5 min-w-4 rounded-full bg-[var(--color-accent)] px-1 text-center text-[0.6875rem] font-semibold leading-4 tabular-nums text-[var(--color-on-accent)]"
            >
              {running}
            </span>
          )}
          {hasNews && (
            <span
              aria-hidden="true"
              className="absolute bottom-1 right-0.5 h-2 w-2 rounded-full bg-[var(--color-accent)]"
            />
          )}
        </Button>
      </PopoverTrigger>
      <PopoverContent
        ref={content}
        align="end"
        collisionPadding={8}
        aria-labelledby={TITLE_ID}
        className="flex max-h-[min(30rem,var(--radix-popover-content-available-height))] w-[26rem] max-w-[calc(100vw-1rem)] flex-col p-0"
        onOpenAutoFocus={(event) => {
          // The first button can be "Cancel": a held Enter key must not press it.
          event.preventDefault();
          content.current?.focus();
        }}
      >
        <h2 id={TITLE_ID} className="k-popover-title px-4 pt-3">
          {t("jobs.title")}
        </h2>
        {jobs.length === 0 ? (
          <p className="k-caption px-4 pb-4 text-pretty">{t("jobs.none")}</p>
        ) : (
          <ul className="min-h-0 overflow-y-auto px-4" aria-labelledby={TITLE_ID}>
            {jobs.reverse().map((job) => (
              <JobRow key={job.id} job={job} onOpened={() => change(false)} />
            ))}
          </ul>
        )}
      </PopoverContent>
      <JobVoice jobs={Array.from(jobsById.values())} />
    </Popover>
  );
}

const lastChange = (job: Job) => job.finishedAt ?? job.startedAt;

/** Says the start and the end of a job to a screen reader, on each screen. The
 * shares stay silent, because they change all the time. */
function JobVoice({ jobs }: { jobs: Job[] }) {
  const textsOf = useJobTexts();
  const newest = jobs.reduce<Job | undefined>(
    (best, job) => (best === undefined || lastChange(job) >= lastChange(best) ? job : best),
    undefined,
  );
  const texts = newest && textsOf({ ...newest, progress: null });
  return (
    <span className="k-sr-only" aria-live="polite" data-testid="job-voice">
      {/* The key makes a second job with the same words a new text. */}
      {texts && <span key={newest.id}>{`${texts.name}: ${texts.status}`}</span>}
    </span>
  );
}
