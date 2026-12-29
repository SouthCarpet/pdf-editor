import { useState } from "react";
import { useTranslation } from "react-i18next";
import { formatDecimal } from "@/i18n/format";
import { ToolFile } from "@/components/files/ToolFiles";
import { useToolFile } from "@/components/files/useFileList";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { ToolRun } from "./ToolRun";
import { AlertNote } from "./options/fields";
import { useToolJob } from "@/hooks/useToolJob";
import { commands } from "@/tauri/commands";
import { pickTarget } from "@/lib/pickTarget";
import {
  CompressOptions,
  DEFAULT_COMPRESS_OPTIONS,
  type CompressOptionsValue,
} from "./options/CompressOptions";

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${formatDecimal(n / 1024, 1)} KB`;
  return `${formatDecimal(n / (1024 * 1024), 2)} MB`;
}

export function CompressTool() {
  const { t } = useTranslation();
  const chosen = useToolFile();
  const file = chosen.path;
  const [options, setOptions] = useState<CompressOptionsValue>(DEFAULT_COMPRESS_OPTIONS);
  const job = useToolJob("compress");
  const { before_bytes: before, after_bytes: after } = job.last?.numbers ?? {};

  async function onRun() {
    if (!file) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "compressed.pdf",
    });
    if (!out) return;
    await job.run(
      (job_id) => commands.compressPdfCmd({ input: file, output: out, options, job_id }),
      [file],
    );
  }

  return (
    <ToolPage title={t("tools.compress")} description={t("tools:compress.description")}>
      <ToolFile chosen={chosen} />
      <CompressOptions value={options} onChange={setOptions} />
      <ToolRun
        label={t("tools:compress.run")}
        isReady={file !== null}
        job={job}
        onRun={onRun}
      />
      {before !== undefined && after !== undefined && <SizeChange before={before} after={after} />}
      <ProgressList tools={["compress"]} />
    </ToolPage>
  );
}

/** The size of the file before and after the last job of the page. */
function SizeChange({ before, after }: { before: number; after: number }) {
  const { t } = useTranslation("tools");
  const isSmaller = after < before;
  return (
    <>
      <dl className="k-summary">
        <div className="k-summary-row">
          <dt>{t("compress.before")}</dt>
          <dd className="k-summary-value k-num">{formatBytes(before)}</dd>
        </div>
        <div className="k-summary-row">
          <dt>{t("compress.after")}</dt>
          <dd className="k-summary-value k-num">{formatBytes(after)}</dd>
        </div>
        {isSmaller && (
          <div className="k-summary-row">
            <dt>{t("compress.saved")}</dt>
            <dd className="k-summary-value k-num">
              {`${formatDecimal(((before - after) / before) * 100, 1)}%`}
            </dd>
          </div>
        )}
      </dl>
      {!isSmaller && <AlertNote kind="info">{t("compress.not_smaller")}</AlertNote>}
    </>
  );
}
