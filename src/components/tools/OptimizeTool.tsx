import { invokeCommand } from "@/tauri/bridge";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ToolFile } from "@/components/files/ToolFiles";
import { useToolFile } from "@/components/files/useFileList";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { ToolRun } from "./ToolRun";
import { AlertNote } from "./options/fields";
import { useToolJob } from "@/hooks/useToolJob";
import { commands } from "@/tauri/commands";
import { pickTarget } from "@/lib/pickTarget";
import { commandErrorText } from "@/lib/saveError";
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
import { choosesNothing } from "./options/defaults";

export function OptimizeTool() {
  const { t } = useTranslation();
  const chosen = useToolFile();
  const { path: file, version } = chosen;
  const [opts, setOpts] = useState<OptimizeOptionsValue>(DEFAULT_OPTIMIZE_OPTIONS);
  const job = useToolJob("optimize");
  const ocrPages = job.last?.numbers?.ocr_pages;
  const isEmpty = choosesNothing(opts);

  async function onRun() {
    if (!file) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "optimized.pdf",
    });
    if (!out) return;
    await job.run(
      async (job_id) => {
        const result = await commands.optimizePdfCmd({
          input: file,
          output: out,
          options: opts,
          job_id,
        });
        // A run with no OCR also says "0 pages", which is no news.
        if (result.status === "error" || opts.ocr_language !== null) return result;
        return { status: "ok", data: { output_paths: result.data.output_paths } };
      },
      [file],
    );
  }

  return (
    <ToolPage title={t("tools.optimize")} description={t("tools:optimize.description")}>
      <ToolFile chosen={chosen} />
      {file && (
        <div className="min-h-10" aria-live="polite">
          {!isEmpty && (
            <Estimate key={`${version}|${JSON.stringify(opts)}`} file={file} options={opts} />
          )}
        </div>
      )}
      <OptimizeOptions value={opts} onChange={setOpts} />
      <ToolRun
        label={t("tools:optimize.run")}
        isReady={file !== null && !isEmpty && opts.ocr_language !== ""}
        missing={isEmpty ? t("errors:optimize_nothing") : undefined}
        job={job}
        onRun={onRun}
      />
      {ocrPages !== undefined && (
        <AlertNote kind="info">
          {ocrPages === 0
            ? t("tools:optimize.ocr_no_scan")
            : t("tools:optimize.ocr_done", { count: ocrPages })}
        </AlertNote>
      )}
      <ProgressList tools={["optimize"]} />
    </ToolPage>
  );
}

type Found = { size: OptimizeEstimate } | { error: string };

/** The size that the file would have. Another file or another option makes a
 * new one, which starts with the word that the app counts. */
function Estimate({ file, options }: { file: string; options: OptimizeOptionsValue }) {
  const { t } = useTranslation("tools");
  const [found, setFound] = useState<Found | null>(null);

  useEffect(() => {
    let isWanted = true;
    const cancel = scheduleEstimate(() => {
      void invokeCommand<OptimizeEstimate>("estimate_optimize_cmd", {
        args: { input: file, options },
      })
        .then(
          (size): Found => ({ size }),
          (error: unknown): Found => ({ error: commandErrorText(error) }),
        )
        .then((answer) => {
          if (isWanted) setFound(answer);
        });
    });
    return () => {
      isWanted = false;
      cancel();
    };
  }, [file, options]);

  if (found === null) {
    return (
      <div className="k-caption flex items-center gap-2">
        <span className="k-mark k-mark--half" aria-hidden="true" />
        <span>{t("optimize.estimate_loading")}</span>
      </div>
    );
  }
  if ("error" in found) {
    return (
      <AlertNote kind="error">{t("optimize.estimate_error", { error: found.error })}</AlertNote>
    );
  }
  const { size } = found;
  const difference = formatBytes(Math.abs(size.current_bytes - size.estimated_bytes));
  return (
    <div>
      <p>
        {t("optimize.estimate_summary", {
          current: formatBytes(size.current_bytes),
          estimated: formatBytes(size.estimated_bytes),
          percent: estimatePercent(size),
        })}
      </p>
      <p className="k-caption">
        {t("optimize.estimate_difference", { difference })}{" "}
        {size.method === "dry_run"
          ? t("optimize.estimate_method_dry_run")
          : t("optimize.estimate_method_heuristic")}
      </p>
      {options.ocr_language !== null && (
        <p className="k-caption">{t("optimize.estimate_no_ocr")}</p>
      )}
    </div>
  );
}
