import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ToolFile } from "@/components/files/ToolFiles";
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
  const [file, setFile] = useState<string | null>(null);
  const [options, setOptions] = useState<ExtractOptionsValue>(DEFAULT_EXTRACT_OPTIONS);
  const job = useToolJob("extract");

  const total = usePageCount(file);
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
      <ToolFile path={file} onChange={setFile} />
      <ExtractOptions value={options} onChange={setOptions} total={total} />
      <ToolRun label={t("tools:extract.run")} isReady={file !== null && pages !== null} job={job} onRun={onRun} />
      <ProgressList tools={["extract"]} />
    </ToolPage>
  );
}
