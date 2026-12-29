import { useTranslation } from "react-i18next";
import { formatPercent } from "@/i18n/format";
import { fileName } from "@/lib/filePath";
import type { Job, JobStatus } from "@/stores/jobsStore";

export interface JobTexts {
  tool: string;
  /** The name of the file, or of the first one and how many more. */
  files: string;
  /** The tool and its files, to tell one job from the others. */
  name: string;
  /** The state, with the percent when the tool gives a share. */
  status: string;
}

/** The words for a job, the same ones in each list and for a screen reader. */
export function useJobTexts(): (job: Job) => JobTexts {
  const { t } = useTranslation();
  // Built at each draw. An id with no name here shows as it is.
  const tools: Record<string, string> = {
    merge: t("common:tools.merge"),
    split: t("common:tools.split"),
    extract: t("common:tools.extract"),
    optimize: t("common:tools.optimize"),
    compress: t("common:tools.compress"),
    unlock: t("common:tools.unlock"),
    convert_export: t("common:tools.convert_export"),
    convert_import: t("common:tools.convert_import"),
  };
  const statuses: Record<JobStatus, string> = {
    pending: t("tools:progress.pending"),
    running: t("tools:progress.running"),
    cancelling: t("tools:progress.cancelling"),
    done: t("tools:progress.done"),
    error: t("tools:progress.error"),
    cancelled: t("tools:progress.cancelled"),
  };
  return ({ toolId, status, progress, inputPaths: [first = "", ...more] }) => {
    const tool = tools[toolId] ?? toolId;
    const name = fileName(first);
    const files = more.length === 0 ? name : t("tools:progress.files", { name, count: more.length });
    const hasShare = status === "running" && progress !== null;
    return {
      tool,
      files,
      name: `${tool}, ${files}`,
      status: hasShare ? `${statuses[status]} ${formatPercent(progress)}` : statuses[status],
    };
  };
}
