import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { ToolFile } from "@/components/files/ToolFiles";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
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
  const { run, cancelActive, activeId } = useToolJob("extract");

  const total = usePageCount(file);
  const { pages } = readPageList(options.pageInput, total);

  async function onRun() {
    if (!file || !pages) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "extracted.pdf",
    });
    if (!out) return;
    await run(
      (job_id) => commands.extractPagesCmd({ input: file, pages, output: out, job_id }),
      [file],
    );
  }

  return (
    <ToolPage title={t("tools.extract")} description={t("tools:extract.description")}>
      <ToolFile path={file} onChange={setFile} />
      <ExtractOptions value={options} onChange={setOptions} total={total} />
      <div className="flex gap-2">
        <Button disabled={!file || !pages || !!activeId} onClick={onRun}>
          {t("tools:extract.run")}
        </Button>
        {activeId && (
          <Button variant="outline" onClick={cancelActive}>
            {t("cancel")}
          </Button>
        )}
      </div>
      <ProgressList />
    </ToolPage>
  );
}
