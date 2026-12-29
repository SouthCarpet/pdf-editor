// The card of OCR of an open document: the run with Cancel, then its result
// or its error (plan 177 A4). It stays until the user closes it.
import type { CSSProperties, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import type { OcrResult } from "@/bindings";
import { Button } from "@/components/ui/button";
import { useDocumentOcr } from "@/hooks/useDocumentOcr";
import { formatDecimal } from "@/i18n/format";
import { saveErrorText } from "@/lib/saveError";
import type { CommandError } from "@/lib/workFiles";
import { cn } from "@/lib/utils";
import type { OcrRun } from "@/stores/ocrRunStore";
import { useWorkspace } from "@/stores/workspaceStore";

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

export function OcrCard({ docPath }: { docPath: string }) {
  const { state, saveWaits, cancel, dismiss } = useDocumentOcr(docPath);
  if (state?.kind === "run") {
    if (!state.reading) return null;
    return <RunningCard run={state} saveWaits={saveWaits} onCancel={cancel} />;
  }
  if (state?.kind === "done") {
    return <ResultCard result={state.result} outputPath={state.outputPath} onClose={dismiss} />;
  }
  if (state?.kind === "failed") return <FailedCard error={state.error} onClose={dismiss} />;
  return null;
}

// Beside the tool panel (18rem and the page margin), not over it: a run can take
// minutes, and the user works on meanwhile. A long error text scrolls inside the card.
const CARD =
  "fixed z-50 max-h-[calc(100vh-8rem)] w-[380px] overflow-y-auto break-words rounded-lg border border-[var(--color-border)] bg-[var(--color-surface-raised)] p-4";

const BESIDE_THE_PANEL = "right-[20.75rem] bottom-6";
// Organize has no tool panel. Its bar with "Apply changes" is at the bottom,
// with two lines in a small window, and stays free.
const ABOVE_THE_ORGANIZE_BAR = "right-10 bottom-28";

/** The title and the parts below it. `onClose` adds the close button. */
function Card({
  title,
  isError = false,
  onClose,
  children,
}: {
  title: string;
  isError?: boolean;
  onClose?: () => void;
  children: ReactNode;
}) {
  const { t } = useTranslation("common");
  const isOrganize = useWorkspace((s) => s.activeTool === "organize");
  return (
    <section
      role={isError ? "alert" : undefined}
      aria-label={title}
      className={cn(CARD, isOrganize ? ABOVE_THE_ORGANIZE_BAR : BESIDE_THE_PANEL, "space-y-2 text-xs")}
    >
      <div className="flex items-start justify-between gap-3">
        <h2 role={isError ? undefined : "status"} className="text-sm font-semibold text-balance">
          {title}
        </h2>
        {onClose && (
          <button
            type="button"
            aria-label={t("ocr_result.close")}
            onClick={onClose}
            className="-m-2 inline-flex size-10 items-center justify-center rounded-md text-[var(--color-text-muted)] hover:text-[var(--color-text)]"
          >
            <X className="size-4" aria-hidden="true" />
          </button>
        )}
      </div>
      {children}
    </section>
  );
}

function RunningCard({
  run,
  saveWaits,
  onCancel,
}: {
  run: OcrRun;
  saveWaits: boolean;
  onCancel: () => void;
}) {
  const { t } = useTranslation("common");
  return (
    <Card title={run.cancelled ? t("ocr_run.stopping") : t("ocr_run.title")}>
      <RunProgress run={run} />
      {saveWaits && <p className="text-[var(--color-text)]">{t("ocr_run.save_waits")}</p>}
      <div className="flex justify-end">
        <Button variant="outline" disabled={run.cancelled} onClick={onCancel}>
          {t("ocr_run.cancel")}
        </Button>
      </div>
    </Card>
  );
}

/** One page has no steps to show, so it has its number only. */
function RunProgress({ run: { pages, progress } }: { run: OcrRun }) {
  const { t } = useTranslation("common");
  if (typeof pages === "object") {
    return <p className="k-caption">{t("ocr_run.page", { page: pages.page + 1 })}</p>;
  }
  if (progress === null) return <p className="k-caption">{t("ocr_run.looking")}</p>;
  const { done, total } = progress;
  return (
    <>
      <p className="k-caption tabular-nums">{t("ocr_run.progress", { done, total })}</p>
      <div
        role="progressbar"
        aria-label={t("ocr_run.progress_label")}
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={done}
        className="k-progress"
      >
        <span className="k-progress-fill" style={{ "--k-value": done / total } as CSSProperties} />
      </div>
    </>
  );
}

/** These two say that there was no work, not that OCR broke. */
const NOTHING_TO_READ: readonly string[] = ["ocr_no_image_page", "ocr_layer_exists"];

function FailedCard({ error, onClose }: { error: CommandError; onClose: () => void }) {
  const { t } = useTranslation("common");
  const isFailure = !NOTHING_TO_READ.includes(error.key);
  const title = isFailure ? t("ocr_result.failed_title") : t("ocr_result.not_started_title");
  return (
    <Card title={title} isError={isFailure} onClose={onClose}>
      <p className={isFailure ? "text-[var(--color-danger)]" : ""}>{saveErrorText(error)}</p>
      <p className="k-caption">{t("ocr_result.file_unchanged")}</p>
    </Card>
  );
}

function ResultCard({
  result,
  outputPath,
  onClose,
}: {
  result: OcrResult;
  outputPath: string;
  onClose: () => void;
}) {
  const { t } = useTranslation("common");
  const hasText = result.characters_recognized > 0;
  return (
    <Card title={t("ocr_result.title")} onClose={onClose}>
      <p className="tabular-nums">
        {t("ocr_result.summary", {
          count: result.pages_processed,
          characters: result.characters_recognized,
        })}
      </p>
      {result.skipped_pages > 0 && (
        <p>{t("ocr_result.skipped", { count: result.skipped_pages })}</p>
      )}
      {!hasText && <p>{t("ocr_result.no_text")}</p>}
      <p className="k-caption truncate" title={outputPath}>
        {t("ocr_result.output_file", { name: fileName(outputPath) })}
      </p>
      {hasText && <Quality result={result} />}
      {result.backend_notice && (
        <p
          title={saveErrorText(result.backend_notice)}
          className="rounded border border-[var(--color-warning)] bg-[var(--color-warning-soft)] px-2 py-1.5"
        >
          {t("ocr_result.fallback")}
        </p>
      )}
      <p className="k-caption">{t("ocr_result.engine", { engine: result.engine })}</p>
      {result.cache_hits > 0 && (
        <p className="k-caption">{t("ocr_result.cache_hits", { count: result.cache_hits })}</p>
      )}
    </Card>
  );
}

function Quality({ result }: { result: OcrResult }) {
  const { t } = useTranslation("common");
  const lowPages = result.page_confidences.filter((page) => page.low_confidence);
  return (
    <>
      <p className="tabular-nums">
        {result.average_confidence == null
          ? t("ocr_result.confidence_unavailable")
          : t("ocr_result.confidence", { value: formatDecimal(result.average_confidence, 1) })}
      </p>
      {lowPages.length > 0 && (
        <div>
          <p className="font-medium text-[var(--color-warning-text)]">
            {t("ocr_result.low_confidence")}
          </p>
          <ul className="mt-1 flex max-h-24 flex-wrap gap-1 overflow-y-auto">
            {lowPages.map(({ page_number, confidence }) => (
              <li
                key={page_number}
                className="bg-[var(--color-warning-soft)] px-2 py-0.5 tabular-nums"
              >
                {t("ocr_result.page_badge", {
                  page: page_number,
                  value: confidence == null ? "?" : formatDecimal(confidence, 1),
                })}
              </li>
            ))}
          </ul>
        </div>
      )}
    </>
  );
}
