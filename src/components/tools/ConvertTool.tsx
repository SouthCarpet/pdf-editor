import { useState } from "react";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { ToolFile, ToolFiles } from "@/components/files/ToolFiles";
import { useFileList } from "@/components/files/useFileList";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { Button } from "@/components/ui/button";
import { usePageCount } from "@/hooks/usePageCount";
import { useToolJob } from "@/hooks/useToolJob";
import { convertSearch, type ConvertDirection } from "@/lib/convertSearch";
import { hasExtension } from "@/lib/fileOpening";
import { pageChoiceProblem } from "@/lib/pageList";
import { pickTarget } from "@/lib/pickTarget";
import { pickPaths } from "@/tauri/bridge";
import { commands } from "@/tauri/commands";
import {
  ConvertExportOptions,
  DEFAULT_CONVERT_EXPORT_OPTIONS,
  type ConvertExportOptionsValue,
} from "./options/ConvertExportOptions";
import { ConvertImportOptions } from "./options/ConvertImportOptions";
import {
  DEFAULT_CONVERT_IMPORT_OPTIONS,
  importPageProblem,
  isPicture,
  toExportOptions,
} from "./options/defaults";

const IMPORT_TYPES = [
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

/** The file, the options and the run of "PDF to another format". */
function useExport(first: string | null) {
  const [file, setFile] = useState(first);
  const [options, setOptions] = useState<ConvertExportOptionsValue>(DEFAULT_CONVERT_EXPORT_OPTIONS);
  // The id names the job in the list and in the Pipeline of 1.1.0.
  const job = useToolJob("convert_export");
  const total = usePageCount(file);

  async function onRun() {
    if (file === null) return;
    const [dir] = await pickPaths({ directory: true, multiple: false });
    if (!dir) return;
    await job.run(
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

  const isReady = file !== null && pageChoiceProblem(options.pages, total) === null;
  return { file, setFile, options, setOptions, total, job, isReady, onRun };
}

/** The files, the page and the run of "Another format to PDF". */
function useImport(first: string | null) {
  const list = useFileList(first !== null && hasExtension(first, IMPORT_TYPES) ? [first] : []);
  const [page, setPage] = useState(DEFAULT_CONVERT_IMPORT_OPTIONS);
  const job = useToolJob("convert_import");
  const { paths } = list;

  async function onRun() {
    if (paths.length === 0) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "converted.pdf",
    });
    if (!out) return;
    await job.run(
      (job_id) => commands.convertToPdfCmd({ inputs: paths, output: out, page, job_id }),
      paths,
    );
  }

  const isAllPictures = paths.length > 0 && paths.every(isPicture);
  const isWrongPage = isAllPictures && importPageProblem(page) !== null;
  return { list, page, setPage, job, isAllPictures, isReady: paths.length > 0 && !isWrongPage, onRun };
}

/** One tool with two directions. The page holds the files, the options and the
 * run of both, so a look at the other direction loses nothing. */
export function ConvertTool() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  // `strict: false`: the tool also works outside its own route, as in a test.
  const { direction, file = null } = convertSearch(useSearch({ strict: false }));
  const exporting = useExport(direction === "export" ? file : null);
  const importing = useImport(direction === "import" ? file : null);
  const names: Record<ConvertDirection, string> = {
    export: t("tools:convert.from_pdf"),
    import: t("tools:convert.to_pdf"),
  };

  return (
    <ToolPage title={t("tools.convert")} description={t("tools:convert.description")}>
      <div className="k-segmented" role="radiogroup" aria-label={t("tools:convert.direction")}>
        {(["export", "import"] as const).map((option) => (
          <label key={option} className="k-segmented-item">
            <input
              className="k-segmented-input"
              type="radio"
              name="convert-direction"
              value={option}
              checked={direction === option}
              onChange={() =>
                void navigate({ to: "/tools/convert", search: { direction: option }, replace: true })
              }
            />
            <span className="k-segmented-label">{names[option]}</span>
          </label>
        ))}
      </div>
      {direction === "export" ? (
        <>
          <ToolFile
            key="export"
            path={exporting.file}
            refusal={t("tools:convert.refusal_export", { direction: names.import })}
            onChange={exporting.setFile}
          />
          <ConvertExportOptions
            value={exporting.options}
            onChange={exporting.setOptions}
            total={exporting.total}
          />
          <RunButtons {...exporting} />
        </>
      ) : (
        <>
          <ToolFiles
            key="import"
            files={importing.list.files}
            accept={IMPORT_TYPES}
            kindName={t("tools:convert.import_kind")}
            refusal={t("tools:convert.refusal_import", { direction: names.export })}
            onAdd={importing.list.add}
            onRemove={importing.list.remove}
            onMove={importing.list.move}
          />
          {importing.isAllPictures && (
            <ConvertImportOptions value={importing.page} onChange={importing.setPage} />
          )}
          <RunButtons {...importing} />
        </>
      )}
      <ProgressList />
    </ToolPage>
  );
}

interface RunButtonsProps {
  isReady: boolean;
  job: ReturnType<typeof useToolJob>;
  onRun: () => Promise<void>;
}

function RunButtons({ isReady, job, onRun }: RunButtonsProps) {
  const { t } = useTranslation();
  return (
    <div className="flex gap-2">
      <Button disabled={!isReady || job.activeId !== null} onClick={onRun}>
        {t("tools:convert.run")}
      </Button>
      {job.activeId !== null && (
        <Button variant="outline" onClick={job.cancelActive}>
          {t("cancel")}
        </Button>
      )}
    </div>
  );
}
