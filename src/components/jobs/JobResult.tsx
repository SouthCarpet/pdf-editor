import { useState } from "react";
import { TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { useOpenFiles } from "@/components/opening/openFilesContext";
import { filterPdfPaths } from "@/lib/fileOpening";
import { revealSavedFile } from "@/tauri/bridge";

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
  const [isGone, setGone] = useState(false);
  if (paths.length === 0) return null;
  const isOnePdf = paths.length === 1 && filterPdfPaths(paths).length === 1;

  // The app itself says why a file did not open.
  const open = async () => {
    const { focusedPath } = await openPaths(paths);
    if (focusedPath !== null) onOpened?.();
  };
  const show = async () => setGone(!(await showFirstOf(paths)));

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
        aria-label={t("jobs.action_label", { action: t("jobs.show_in_folder"), name })}
        onClick={() => void show()}
      >
        {t("jobs.show_in_folder")}
      </Button>
      {paths.length > 1 && (
        <span className="k-caption">{t("jobs.results", { count: paths.length })}</span>
      )}
      <p role="status" className="basis-full text-sm empty:hidden">
        {isGone && (
          <span className="flex items-start gap-2">
            <TriangleAlert className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
            {t("jobs.result_gone")}
          </span>
        )}
      </p>
    </div>
  );
}

/** Shows the first result that is still there. False when none is. */
async function showFirstOf(paths: readonly string[]): Promise<boolean> {
  for (const path of paths) {
    try {
      await revealSavedFile(path);
      return true;
    } catch {
      // This one was moved or deleted.
    }
  }
  return false;
}
