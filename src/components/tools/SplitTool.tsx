import { pickPaths } from "@/tauri/bridge";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ToolFile } from "@/components/files/ToolFiles";
import { useToolFile } from "@/components/files/useFileList";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { ToolRun } from "./ToolRun";
import { usePageCount } from "@/hooks/usePageCount";
import { useToolJob } from "@/hooks/useToolJob";
import { commands } from "@/tauri/commands";
import {
  DEFAULT_SPLIT_OPTIONS,
  SplitOptions,
  type SplitOptionsValue,
} from "./options/SplitOptions";
import { missingRangePage } from "./options/defaults";

export function SplitTool() {
  const { t } = useTranslation();
  const chosen = useToolFile();
  const { path: file, version } = chosen;
  const [options, setOptions] = useState<SplitOptionsValue>(DEFAULT_SPLIT_OPTIONS);
  const job = useToolJob("split");
  const total = usePageCount(file, version);
  const isReady = file !== null && missingRangePage(options, total) === undefined;

  async function onRun() {
    if (!file) return;
    const [dir] = await pickPaths({ directory: true, multiple: false });
    if (!dir) return;
    const ranges = options.ranges.map((r): [number, number] => [r.from, r.to]);
    await job.run(
      (job_id) => commands.splitPdfCmd({ input: file, ranges, out_dir: dir, job_id }),
      [file],
    );
  }

  return (
    <ToolPage title={t("tools.split")} description={t("tools:split.description")}>
      <ToolFile chosen={chosen} />
      <SplitOptions value={options} onChange={setOptions} total={total} />
      <ToolRun label={t("tools:split.run")} isReady={isReady} job={job} onRun={onRun} />
      <ProgressList tools={["split"]} />
    </ToolPage>
  );
}
