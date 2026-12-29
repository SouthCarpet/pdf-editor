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
import { readPageList } from "@/lib/pageList";
import { pickTarget } from "@/lib/pickTarget";
import {
  DEFAULT_EXTRACT_OPTIONS,
  ExtractOptions,
  type ExtractOptionsValue,
} from "./options/ExtractOptions";

export function ExtractTool() {
  const { t } = useTranslation();
  const chosen = useToolFile();
  const { path: file, version } = chosen;
  const [options, setOptions] = useState<ExtractOptionsValue>(DEFAULT_EXTRACT_OPTIONS);
  const job = useToolJob("extract");

  const total = usePageCount(file, version);
  const { pages } = readPageList(options.pageInput, total);

  async function onRun() {
    if (!file || !pages) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "extracted.pdf",
    });
    if (!out) return;
    await job.run(
      (job_id) => commands.extractPagesCmd({ input: file, pages, output: out, job_id }),
      [file],
    );
  }

  return (
    <ToolPage title={t("tools.extract")} description={t("tools:extract.description")}>
      <ToolFile chosen={chosen} />
      <ExtractOptions value={options} onChange={setOptions} total={total} />
      <ToolRun label={t("tools:extract.run")} isReady={file !== null && pages !== null} job={job} onRun={onRun} />
      <ProgressList tools={["extract"]} />
    </ToolPage>
  );
}
