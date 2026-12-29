import { CircleAlert, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { fileName } from "@/lib/filePath";
import { pathKey } from "@/lib/fileOpening";
import { focusPage } from "@/lib/focusPage";
import { commandErrorText, isCommandError } from "@/lib/saveError";
import { useRecentFiles } from "@/stores/recentFilesStore";
import type { OpenFailure } from "./openPaths";

/** What the app says about the files that did not open. A string is a plain
 * notice, such as the one about files of another type. */
export type OpenProblem = string | OpenFailure[];

function hasKey(failure: OpenFailure, key: string): boolean {
  return isCommandError(failure.error) && failure.error.key === key;
}

function useProblemText(): (problem: OpenProblem) => string {
  const { t } = useTranslation("common");
  return (problem) => {
    if (typeof problem === "string") return problem;
    if (problem.length > 1) {
      return problem.every((failure) => hasKey(failure, "password_required"))
        ? t("errors:password_required")
        : t("opening.some_failed");
    }
    const [failure] = problem;
    const name = fileName(failure.path);
    return hasKey(failure, "file_not_found")
      ? t("opening.not_found", { name, path: failure.path })
      : t("opening.one_failed", { name, error: commandErrorText(failure.error) });
  };
}

/** The recent file that a click did not find. The app takes no row away on
 * its own: its drive can be back in a minute. */
function useMissingRecentFile(problem: OpenProblem): string | null {
  const files = useRecentFiles((state) => state.files);
  if (typeof problem === "string" || problem.length !== 1) return null;
  const [failure] = problem;
  if (!hasKey(failure, "file_not_found")) return null;
  const recent = files.find((file) => pathKey(file.path) === pathKey(failure.path));
  return recent?.path ?? null;
}

export function OpenFilesAlert({ problem, onClose }: { problem: OpenProblem; onClose: () => void }) {
  const { t } = useTranslation("common");
  const textOf = useProblemText();
  const missing = useMissingRecentFile(problem);
  const remove = useRecentFiles((state) => state.remove);

  function close() {
    onClose();
    focusPage();
  }

  return (
    <div
      role="alert"
      className="fixed bottom-4 left-1/2 z-[60] flex w-max max-w-[min(36rem,calc(100vw-2rem))] -translate-x-1/2 items-start gap-3 rounded-md border border-[var(--color-danger)] bg-[var(--color-danger-soft)] px-3 py-2 text-sm text-[var(--color-danger)]"
    >
      <CircleAlert className="mt-1 h-4 w-4 shrink-0" aria-hidden="true" />
      <div className="min-w-0 space-y-2 py-0.5">
        <p className="[overflow-wrap:anywhere]">{textOf(problem)}</p>
        {missing !== null && (
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              void remove(missing);
              close();
            }}
          >
            {t("file_list.remove")}
          </Button>
        )}
      </div>
      <button
        type="button"
        className="shrink-0 rounded p-1 hover:bg-[var(--color-danger-soft)] hover:text-[var(--color-danger)]"
        aria-label={t("close")}
        onClick={close}
      >
        <X className="h-4 w-4" />
      </button>
    </div>
  );
}
