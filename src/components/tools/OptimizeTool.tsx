import { invokeCommand } from "@/tauri/bridge";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { FileDropzone } from "@/components/FileDropzone";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { SelectedFile } from "./SelectedFiles";
import { AlertNote } from "./options/fields";
import { useToolJob } from "@/hooks/useToolJob";
import { commands } from "@/tauri/commands";
import { pickTarget } from "@/lib/pickTarget";
import {
  DEFAULT_OPTIMIZE_OPTIONS,
  OptimizeOptions,
  type OptimizeOptionsValue,
} from "./options/OptimizeOptions";
import {
  estimatePercent,
  formatBytes,
  scheduleEstimate,
  type OptimizeEstimate,
} from "./optimizeEstimate";

export function OptimizeTool() {
  const { t } = useTranslation();
  const [file, setFile] = useState<string | null>(null);
  const [opts, setOpts] = useState<OptimizeOptionsValue>(DEFAULT_OPTIMIZE_OPTIONS);
  const [estimate, setEstimate] = useState<OptimizeEstimate | null>(null);
  const [estimateError, setEstimateError] = useState<string | null>(null);
  const [estimating, setEstimating] = useState(false);
  const [ocrPages, setOcrPages] = useState<number | null>(null);
  const { run, cancelActive, activeId } = useToolJob("optimize");

  useEffect(() => {
    if (!file) return;

    let active = true;
    const cancel = scheduleEstimate(() => {
      void invokeCommand<OptimizeEstimate>("estimate_optimize_cmd", {
        args: { input: file, options: opts },
      })
        .then((result) => {
          if (active) setEstimate(result);
        })
        .catch((error: unknown) => {
          if (!active) return;
          setEstimateError(error instanceof Error ? error.message : String(error));
        })
        .finally(() => {
          if (active) setEstimating(false);
        });
    });

    return () => {
      active = false;
      cancel();
    };
  }, [file, opts]);

  function selectFile(paths: string[]) {
    const next = paths[0] ?? null;
    setFile(next);
    setEstimate(null);
    setEstimateError(null);
    setEstimating(next !== null);
  }

  function changeOptions(next: OptimizeOptionsValue) {
    setOpts(next);
    if (file) {
      setEstimate(null);
      setEstimateError(null);
      setEstimating(true);
    }
  }

  async function onRun() {
    if (!file) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "optimized.pdf",
    });
    if (!out) return;
    setOcrPages(null);
    await run(
      async (job_id) => {
        const result = await commands.optimizePdfCmd({
          input: file,
          output: out,
          options: opts,
          job_id,
        });
        if (result.status === "ok" && opts.ocr_language !== null) {
          setOcrPages(result.data.ocr_pages);
        }
        return result;
      },
      [file],
    );
  }

  return (
    <ToolPage title={t("tools.optimize")} description={t("tools:optimize.description")}>
      <FileDropzone onFiles={selectFile} multiple={false} />
      {file && <SelectedFile path={file} />}
      {file && (
        <div className="min-h-10" aria-live="polite">
          {estimating && (
            <div className="k-caption flex items-center gap-2">
              <span className="k-mark k-mark--half" aria-hidden="true" />
              <span>{t("tools:optimize.estimate_loading")}</span>
            </div>
          )}
          {estimateError && (
            <AlertNote kind="error">
              {t("tools:optimize.estimate_error", { error: estimateError })}
            </AlertNote>
          )}
          {estimate && !estimating && (
            <div>
              <p>
                {t("tools:optimize.estimate_summary", {
                  current: formatBytes(estimate.current_bytes),
                  estimated: formatBytes(estimate.estimated_bytes),
                  percent: estimatePercent(estimate),
                })}
              </p>
              <p className="k-caption">
                {t("tools:optimize.estimate_difference", {
                  difference: formatBytes(
                    Math.abs(estimate.current_bytes - estimate.estimated_bytes),
                  ),
                })}{" "}
                {estimate.method === "dry_run"
                  ? t("tools:optimize.estimate_method_dry_run")
                  : t("tools:optimize.estimate_method_heuristic")}
              </p>
              {opts.ocr_language !== null && (
                <p className="k-caption">{t("tools:optimize.estimate_no_ocr")}</p>
              )}
            </div>
          )}
        </div>
      )}
      <OptimizeOptions value={opts} onChange={changeOptions} />
      <div className="flex gap-2">
        <Button disabled={!file || !!activeId || opts.ocr_language === ""} onClick={onRun}>
          {t("tools:optimize.run")}
        </Button>
        {activeId && (
          <Button variant="outline" onClick={cancelActive}>
            {t("cancel")}
          </Button>
        )}
      </div>
      {ocrPages !== null && (
        <AlertNote kind="info">
          {ocrPages === 0
            ? t("tools:optimize.ocr_no_scan")
            : t("tools:optimize.ocr_done", { count: ocrPages })}
        </AlertNote>
      )}
      <ProgressList />
    </ToolPage>
  );
}
