import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { useOpenFiles } from "@/components/opening/openFilesContext";
import { useShowInFolder } from "@/components/opening/useShowInFolder";
import { filterPdfPaths } from "@/lib/fileOpening";

interface JobResultProps {
  paths: string[];
  /** The tool and its files, for the names of the buttons. */
  name: string;
  onOpened?: () => void;
}

/** What a job made: one PDF opens in the app, and Windows shows the rest. */
export function JobResult({ paths, name, onOpened }: JobResultProps) {
  const { t } = useTranslation("common");
  const { openPaths } = useOpenFiles();
  const showInFolder = useShowInFolder();
  if (paths.length === 0) return null;
  const isOnePdf = paths.length === 1 && filterPdfPaths(paths).length === 1;

  // The app itself says why a file did not open.
  const open = async () => {
    const { focusedPath } = await openPaths(paths);
    if (focusedPath !== null) onOpened?.();
  };

  return (
    <div className="mt-2 flex flex-wrap items-center gap-2">
      {isOnePdf && (
        <Button
          variant="outline"
          size="sm"
          aria-label={t("jobs.action_label", { action: t("jobs.open_result"), name })}
          onClick={() => void open()}
        >
          {t("jobs.open_result")}
        </Button>
      )}
      <Button
        variant="outline"
        size="sm"
        aria-label={t("jobs.action_label", { action: t("show_in_folder"), name })}
        onClick={() => void showInFolder(paths)}
      >
        {t("show_in_folder")}
      </Button>
      {paths.length > 1 && (
        <span className="k-caption">{t("jobs.results", { count: paths.length })}</span>
      )}
    </div>
  );
}
