import { useTranslation } from "react-i18next";
import { ToolFiles } from "@/components/files/ToolFiles";
import { openFile, useFileList } from "@/components/files/useFileList";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { ToolRun } from "./ToolRun";
import { useToolJob } from "@/hooks/useToolJob";
import { commands } from "@/tauri/commands";
import { pickTarget } from "@/lib/pickTarget";

export function MergeTool() {
  const { t } = useTranslation();
  const { files, paths, add, remove, move } = useFileList(openFile);
  const job = useToolJob("merge");

  async function onRun() {
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "merged.pdf",
    });
    if (!out) return;
    await job.run((job_id) => commands.mergePdfsCmd({ inputs: paths, output: out, job_id }), paths);
  }

  return (
    <ToolPage title={t("tools.merge")} description={t("tools:merge.description")}>
      <ToolFiles files={files} onAdd={add} onRemove={remove} onMove={move} />
      {files.length === 1 && <p className="k-caption">{t("tools:merge.need_two")}</p>}
      <ToolRun label={t("tools:merge.run")} isReady={files.length >= 2} job={job} onRun={onRun} />
      <ProgressList tools={["merge"]} />
    </ToolPage>
  );
}
