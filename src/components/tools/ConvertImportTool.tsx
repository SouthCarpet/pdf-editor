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
import { ConvertImportOptions } from "./options/ConvertImportOptions";
import {
  DEFAULT_CONVERT_IMPORT_OPTIONS,
  importPageProblem,
  isPicture,
} from "./options/defaults";

const ACCEPT = [
  "png",
  "jpg",
  "jpeg",
  "tif",
  "tiff",
  "bmp",
  "docx",
  "odt",
  "xlsx",
  "pptx",
  "html",
  "txt",
  "rtf",
  "epub",
];

export function ConvertImportTool() {
  const { t } = useTranslation();
  const [files, setFiles] = useState<string[]>([]);
  const [page, setPage] = useState(DEFAULT_CONVERT_IMPORT_OPTIONS);
  const { run, cancelActive, activeId } = useToolJob("convert_import");
  const isAllPictures = files.length > 0 && files.every(isPicture);
  const isWrongPage = isAllPictures && importPageProblem(page) !== null;

  async function onRun() {
    if (files.length === 0) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "converted.pdf",
    });
    if (!out) return;
    await run((job_id) => commands.convertToPdfCmd({ inputs: files, output: out, page, job_id }), files);
  }

  return (
    <ToolPage title={t("tools.convert_import")} description={t("tools:convert_import.description")}>
      <FileDropzone onFiles={(p) => setFiles((prev) => [...prev, ...p])} multiple accept={ACCEPT} />
      <SelectedFiles files={files} onRemove={(i) => setFiles((prev) => prev.filter((_, j) => j !== i))} />
      {isAllPictures && <ConvertImportOptions value={page} onChange={setPage} />}
      <div className="flex gap-2">
        <Button disabled={files.length === 0 || isWrongPage || !!activeId} onClick={onRun}>
          {t("tools:convert_import.run")}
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
