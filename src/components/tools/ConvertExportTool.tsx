import { pickPaths } from "@/tauri/bridge";
import { useState } from "react";
import { useSearch } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { FileDropzone } from "@/components/FileDropzone";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { SelectedFile } from "./SelectedFiles";
import { usePageCount } from "@/hooks/usePageCount";
import { useToolJob } from "@/hooks/useToolJob";
import { pageChoiceProblem } from "@/lib/pageList";
import { commands } from "@/tauri/commands";
import {
  ConvertExportOptions,
  DEFAULT_CONVERT_EXPORT_OPTIONS,
  type ConvertExportOptionsValue,
} from "./options/ConvertExportOptions";
import { toExportOptions } from "./options/defaults";

export function ConvertExportTool() {
  const { t } = useTranslation();
  // Plan 060 task T1 (R3): opened from the workspace toolbar with the
  // active document pre-filled, so the user does not pick the same file
  // again. Opened standalone (from the tool tile), `search.file` is absent
  // and the dropzone behaves exactly as before.
  // Plan 061 T1 fix wave (F1): `strict: false` so this component does not
  // throw when mounted outside the "/tools/convert/export" route (e.g. in
  // a test harness or an error boundary's fallback tree).
  const search = useSearch({ strict: false });
  const [file, setFile] = useState<string | null>(
    typeof search.file === "string" ? search.file : null,
  );
  const [options, setOptions] = useState<ConvertExportOptionsValue>(DEFAULT_CONVERT_EXPORT_OPTIONS);
  const { run, cancelActive, activeId } = useToolJob("convert_export");
  const total = usePageCount(file);
  const isReady = file !== null && pageChoiceProblem(options.pages, total) === null;

  async function onRun() {
    if (!file) return;
    const [dir] = await pickPaths({ directory: true, multiple: false });
    if (!dir) return;
    await run(
      (job_id) =>
        commands.convertPdfExportCmd({
          input: file,
          options: toExportOptions(options),
          out_dir: dir,
          job_id,
        }),
      [file],
    );
  }

  return (
    <ToolPage title={t("tools.convert_export")} description={t("tools:convert_export.description")}>
      <FileDropzone onFiles={(p) => setFile(p[0] ?? null)} multiple={false} />
      {file && <SelectedFile path={file} />}
      <ConvertExportOptions value={options} onChange={setOptions} total={total} />
      <div className="flex gap-2">
        <Button disabled={!isReady || !!activeId} onClick={onRun}>
          {t("tools:convert_export.run")}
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
