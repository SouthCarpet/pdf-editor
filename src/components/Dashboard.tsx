import { useId } from "react";
import { FolderOpen } from "lucide-react";
import { useTranslation } from "react-i18next";
import { RecentFiles } from "./RecentFiles";
import { ToolTile } from "./ToolTile";
import { Button } from "./ui/button";
import { useOpenFiles } from "./opening/openFilesContext";
import { TOOLS, type ToolGroup } from "@/config/tools";

// Home (spec 6.6): two groups of tools, then the recent files as a ruled list
// on the paper, not cards. Projects and Pipeline have their tab in the header.
export function Dashboard() {
  const { t } = useTranslation("dashboard");
  const { browseForPdfs } = useOpenFiles();

  return (
    <div className="mx-auto max-w-6xl space-y-8">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-2xl font-bold">{t("title")}</h1>
        <Button className="gap-2" onClick={() => void browseForPdfs()}>
          <FolderOpen className="h-4 w-4" aria-hidden="true" />
          {t("open_pdfs")}
        </Button>
      </div>

      <ToolSection title={t("document_heading")} group="document" />
      <ToolSection title={t("files_heading")} group="files" />

      <RecentFiles />
    </div>
  );
}

/** One group of tools, with its heading as the name of the region. */
function ToolSection({ title, group }: { title: string; group: ToolGroup }) {
  const headingId = useId();
  return (
    <section aria-labelledby={headingId}>
      <h2 id={headingId} className="mb-2 text-lg font-semibold">
        {title}
      </h2>
      <ul className="grid grid-cols-2 gap-x-6 sm:grid-cols-3 lg:grid-cols-4">
        {TOOLS.filter((tool) => tool.group === group).map((tool) => (
          <li key={tool.id}>
            <ToolTile tool={tool} />
          </li>
        ))}
      </ul>
    </section>
  );
}
