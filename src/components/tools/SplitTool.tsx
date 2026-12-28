import { pickPaths } from "@/tauri/bridge";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { FileDropzone } from "@/components/FileDropzone";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { SelectedFile } from "./SelectedFiles";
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
  const [file, setFile] = useState<string | null>(null);
  const [options, setOptions] = useState<SplitOptionsValue>(DEFAULT_SPLIT_OPTIONS);
  const { run, cancelActive, activeId } = useToolJob("split");
  const total = usePageCount(file);
  const isReady = file !== null && missingRangePage(options, total) === undefined;

  async function onRun() {
    if (!file) return;
    const [dir] = await pickPaths({ directory: true, multiple: false });
    if (!dir) return;
    const ranges = options.ranges.map((r): [number, number] => [r.from, r.to]);
    await run(
      (job_id) => commands.splitPdfCmd({ input: file, ranges, out_dir: dir, job_id }),
      [file],
    );
  }

  return (
    <ToolPage title={t("tools.split")} description={t("tools:split.description")}>
      <FileDropzone onFiles={(p) => setFile(p[0] ?? null)} multiple={false} />
      {file && <SelectedFile path={file} />}
      <SplitOptions value={options} onChange={setOptions} total={total} />
      <div className="flex gap-2">
        <Button disabled={!isReady || !!activeId} onClick={onRun}>
          {t("tools:split.run")}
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
