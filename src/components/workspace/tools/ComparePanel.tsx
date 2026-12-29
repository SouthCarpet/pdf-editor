import { useState } from "react";
import { useTranslation } from "react-i18next";
import { formatDecimal } from "@/i18n/format";
import { Button } from "@/components/ui/button";
import { commands } from "@/bindings";
import type { TextDiffResult, VisualDiffPage } from "@/bindings";
import { fileOnDisk } from "@/lib/documentFiles";
import { useDocuments } from "@/stores/documentStore";
import { pickPaths } from "@/tauri/bridge";
import { saveErrorText } from "@/lib/saveError";
import {
  CompareOptions,
  DEFAULT_COMPARE_OPTIONS,
  type CompareOptionsValue,
} from "@/components/tools/options/CompareOptions";
import { TextDifferences } from "./TextDifferences";

export type CompareMode = "visual" | "text";

/**
 * Plan 177 A1: the result of one comparison, with its two files and the
 * number of saves in the app (`saveCount`) at the start of the run. A result
 * is shown only while all three are the same.
 */
export interface CompareOutcome {
  left: string;
  right: string;
  saves: number;
  visual: VisualDiffPage[] | null;
  text: TextDiffResult | null;
}

/** Why a comparison has no result, with what it compared. */
interface CompareProblem {
  left: string;
  right: string;
  mode: CompareMode;
  text: string;
}

type Answer<T> =
  | { status: "ok"; data: T }
  | { status: "error"; error: Parameters<typeof saveErrorText>[0] };

interface Props {
  leftPath: string | null;
  rightPath: string | null;
  mode: CompareMode;
  setLeftPath: (path: string | null) => void;
  setRightPath: (path: string | null) => void;
  setMode: (mode: CompareMode) => void;
  /** The result for the two files now; `null` when there is none or when it is
   * out of date. */
  outcome: CompareOutcome | null;
  /** True when the result for the two files is from before a save. */
  outdated: boolean;
  onOutcome: (outcome: CompareOutcome | null) => void;
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

export function ComparePanel({
  leftPath,
  rightPath,
  mode,
  setLeftPath,
  setRightPath,
  setMode,
  outcome,
  outdated,
  onOutcome,
}: Props) {
  const { t } = useTranslation("workspace");
  const documentMap = useDocuments((state) => state.documents);
  // The job of the comparison that runs, for Cancel.
  const [job, setJob] = useState<string | null>(null);
  const [problem, setProblem] = useState<CompareProblem | null>(null);
  // The user can choose another file during a run, and its error can come
  // after that: it is not about the pair on the screen.
  const isOfThisPair =
    problem?.left === leftPath && problem.right === rightPath && problem.mode === mode;
  const [showOpenTabs, setShowOpenTabs] = useState(false);
  const [options, setOptions] = useState<CompareOptionsValue>({
    ...DEFAULT_COMPARE_OPTIONS,
    mode,
  });
  // Plan 177 A1, fix round 1, finding 4: a tab shows its last saved copy, so
  // Compare takes that file for it.
  const otherOpenDocuments = Array.from(documentMap.values())
    .map((document) => ({ id: document.id, path: fileOnDisk(document.id) }))
    .filter((document) => document.path !== leftPath)
    .slice(0, 4);

  function clearResults() {
    setProblem(null);
    onOutcome(null);
  }

  function chooseLeft(path: string) {
    clearResults();
    setLeftPath(path);
    if (rightPath === path) setRightPath(null);
  }

  function chooseRight(path: string) {
    clearResults();
    setShowOpenTabs(false);
    setRightPath(path);
  }

  async function pick(side: "left" | "right") {
    const selected = await pickPaths({
      multiple: false,
      directory: false,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    const path = selected[0];
    if (!path) return;
    if (side === "left") chooseLeft(path);
    else chooseRight(path);
  }

  function setOptionsAndMode(next: CompareOptionsValue) {
    setOptions(next);
    if (next.mode !== mode) {
      clearResults();
      setMode(next.mode);
    }
  }


  async function runCompare() {
    if (!leftPath || !rightPath) return;
    // All three are taken at the start: the user can change a document or save
    // during the run.
    const startedWith = {
      left: leftPath,
      right: rightPath,
      saves: useDocuments.getState().saveCount,
    };
    const files = { left: leftPath, right: rightPath, job_id: crypto.randomUUID() };
    setJob(files.job_id);
    setProblem(null);
    /** The result of a command, or null after it said why there is none. A
     * stopped run says nothing: the user stopped it. */
    function resultOf<T>(answer: Answer<T>): T | null {
      if (answer.status === "ok") return answer.data;
      if (answer.error.key !== "cancelled") {
        const { left, right } = files;
        setProblem({ left, right, mode, text: saveErrorText(answer.error) });
      }
      return null;
    }
    try {
      if (mode === "visual") {
        const answer = await commands.compareVisualCmd({
          ...files,
          dpi: options.visualDpi,
          tolerance: options.visualTolerancePercent / 100,
        });
        const visual = resultOf(answer);
        if (visual) onOutcome({ ...startedWith, visual: visual.pages, text: null });
      } else {
        const text = resultOf(await commands.compareTextCmd(files));
        if (text) onOutcome({ ...startedWith, visual: null, text });
      }
    } finally {
      setJob(null);
    }
  }

  return renderPanel();

  function renderPanel() {
    return (
      <section aria-label={t("compare.panel_label")} className="space-y-4">
        <h2 className="text-sm font-semibold text-balance">{t("compare.title")}</h2>

        <DocumentSelection
          label={t("compare.left_document")}
          path={leftPath}
          emptyLabel={t("compare.select_first")}
          actionLabel={leftPath ? t("compare.change") : t("compare.pick_file")}
          onAction={() => void pick("left")}
        />

        {renderSecondDocumentPicker()}

        {rightPath ? (
          <DocumentSelection
            label={t("compare.right_document")}
            path={rightPath}
            emptyLabel={t("compare.select_second")}
            actionLabel={t("compare.change")}
            onAction={() => {
              clearResults();
              setRightPath(null);
            }}
          />
        ) : null}

        {leftPath && rightPath ? (
          <>
            <CompareOptions value={options} onChange={setOptionsAndMode} />
            <Button
              className="min-h-[var(--control-h)] w-full"
              onClick={() => void (job === null ? runCompare() : commands.cancelJob(job))}
            >
              {job === null ? t("compare.run") : t("cancel", { ns: "common" })}
            </Button>
            {job !== null && (
              <p role="status" className="text-xs text-[var(--color-text-muted)]">
                {t("compare.running")}
              </p>
            )}
          </>
        ) : null}

        {problem !== null && isOfThisPair ? (
          <p role="alert" className="text-xs text-[var(--color-danger)]">
            {problem.text}
          </p>
        ) : null}

        <OutcomeView mode={mode} outcome={outcome} outdated={outdated} />
      </section>
    );
  }
  function renderSecondDocumentPicker() {
    if (!leftPath || rightPath) return null;
    return (
      <div className="space-y-3 border-t border-[var(--color-border)] pt-4">
        <p className="text-pretty text-sm font-medium">{t("compare.select_second")}</p>
        <Button className="min-h-[var(--control-h)] w-full" onClick={() => void pick("right")}>
          {t("compare.pick_file")}
        </Button>
        <Button
          className="min-h-[var(--control-h)] w-full"

          variant="outline"
          disabled={otherOpenDocuments.length === 0}
          onClick={() => setShowOpenTabs((visible) => !visible)}
        >
          {t("compare.pick_open_tab")}
        </Button>
        {showOpenTabs ? (
          <div className="space-y-1" aria-label={t("compare.open_tabs_label")}>
            {otherOpenDocuments.map((document) => (
              <Button
                key={document.id}
                className="min-h-[var(--control-h)] w-full justify-start px-3"

                variant="ghost"
                title={document.path}
                onClick={() => chooseRight(document.path)}
              >
                <span className="truncate">{fileName(document.path)}</span>
              </Button>
            ))}
          </div>
        ) : null}
        {otherOpenDocuments.length === 0 ? (
          <p className="text-pretty text-xs text-[var(--color-text-muted)]">
            {t("compare.no_open_tabs")}
          </p>
        ) : null}
      </div>
    );
  }
}

function DocumentSelection({
  label,
  path,
  emptyLabel,
  actionLabel,
  onAction,
}: {
  label: string;
  path: string | null;
  emptyLabel: string;
  actionLabel: string;
  onAction: () => void;
}) {
  return (
    <div className="space-y-1.5">
      <div className="text-xs font-medium text-[var(--color-text-muted)]">{label}</div>
      <div className="flex items-center gap-2">
        <span className="min-w-0 flex-1 truncate text-xs" title={path ?? undefined}>
          {path ? fileName(path) : emptyLabel}
        </span>
        <Button className="min-h-[var(--control-h)] shrink-0" variant="outline" onClick={onAction}>
          {actionLabel}
        </Button>
      </div>
    </div>
  );
}

/** The result of the last comparison, or the note that says it is out of date. */
function OutcomeView({
  mode,
  outcome,
  outdated,
}: {
  mode: CompareMode;
  outcome: CompareOutcome | null;
  outdated: boolean;
}) {
  const { t } = useTranslation("workspace");
  if (outdated) {
    return (
      <p role="status" className="text-pretty text-xs text-[var(--color-text-muted)]">
        {t("compare.result_outdated")}
      </p>
    );
  }
  if (outcome === null) return null;
  return <CompareResults mode={mode} visualResult={outcome.visual} textResult={outcome.text} />;
}

function CompareResults({
  mode,
  visualResult,
  textResult,
}: {
  mode: CompareMode;
  visualResult: VisualDiffPage[] | null;
  textResult: TextDiffResult | null;
}) {
  const { t } = useTranslation("workspace");
  if (mode === "visual" && visualResult) {
    const changedPages = visualResult.filter(
      (page) => page.changed_pixel_ratio != null && page.changed_pixel_ratio > 0,
    );
    return (
      <div className="space-y-2 border-t border-[var(--color-border)] pt-4 text-xs">
        <h3 className="font-medium">{t("compare.results")}</h3>
        {changedPages.length === 0 ? (
          <p className="text-pretty text-[var(--color-text-muted)]">
            {t("compare.no_visual_differences")}
          </p>
        ) : (
          <ul className="space-y-1">
            {changedPages.map((page) => (
              <li
                key={page.page_index}
                className="rounded-md bg-[var(--color-warning-soft)] px-2 py-1.5 text-[var(--color-text)] tabular-nums"
              >
                {t("compare.visual_page_change", {
                  page: page.page_index + 1,
                  percent: formatDecimal((page.changed_pixel_ratio ?? 0) * 100, 1),
                })}
              </li>
            ))}
          </ul>
        )}
      </div>
    );
  }

  if (mode === "text" && textResult) return <TextDifferences result={textResult} />;

  return null;
}
