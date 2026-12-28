import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { FileDropzone } from "@/components/FileDropzone";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { SelectedFiles } from "./SelectedFiles";
import { useToolJob } from "@/hooks/useToolJob";
import { commands } from "@/tauri/commands";
import { pickTarget } from "@/lib/pickTarget";

export function MergeTool() {
  const { t } = useTranslation();
  const [files, setFiles] = useState<string[]>([]);
  const { run, cancelActive, activeId } = useToolJob("merge");

  async function onRun() {
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "merged.pdf",
    });
    if (!out) return;
    await run((job_id) => commands.mergePdfsCmd({ inputs: files, output: out, job_id }), files);
  }

  return (
    <ToolPage title={t("tools.merge")} description={t("tools:merge.description")}>
      <FileDropzone onFiles={(p) => setFiles((prev) => [...prev, ...p])} multiple />
      <SelectedFiles files={files} onRemove={(i) => setFiles((prev) => prev.filter((_, j) => j !== i))} />
      <div className="flex gap-2">
        <Button disabled={files.length < 2 || !!activeId} onClick={onRun}>
          {t("tools:merge.run")}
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
