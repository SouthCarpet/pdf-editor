import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { ToolFiles } from "@/components/files/ToolFiles";
import { useFileList } from "@/components/files/useFileList";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { useToolJob } from "@/hooks/useToolJob";
import { commands } from "@/tauri/commands";
import { pickTarget } from "@/lib/pickTarget";

export function MergeTool() {
  const { t } = useTranslation();
  const { files, paths, add, remove, move } = useFileList();
  const { run, cancelActive, activeId } = useToolJob("merge");

  async function onRun() {
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "merged.pdf",
    });
    if (!out) return;
    await run((job_id) => commands.mergePdfsCmd({ inputs: paths, output: out, job_id }), paths);
  }

  return (
    <ToolPage title={t("tools.merge")} description={t("tools:merge.description")}>
      <ToolFiles files={files} onAdd={add} onRemove={remove} onMove={move} />
      {files.length === 1 && <p className="k-caption">{t("tools:merge.need_two")}</p>}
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
