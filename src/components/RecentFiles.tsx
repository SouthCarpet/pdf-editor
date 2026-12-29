import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { FileRow } from "@/components/files/FileRow";
import { useRowFocus } from "@/components/files/useRowFocus";
import { useOpenFiles } from "@/components/opening/openFilesContext";
import { Button } from "@/components/ui/button";
import { shortFolders } from "@/lib/filePath";
import { focusPage } from "@/lib/focusPage";
import { MAX_RECENT_FILES, useRecentFiles } from "@/stores/recentFilesStore";

const FIRST_ROWS = 4;
const MORE_ROWS = 12;

/** The recent files of Home (spec 6.6). A row opens its file as "Open PDF"
 * does, so a file that is gone, locked or damaged says the same. */
export function RecentFiles() {
  const { t } = useTranslation("dashboard");
  const headingId = useId();
  const { openPaths } = useOpenFiles();
  const { files, refresh, remove } = useRecentFiles();
  const [shown, setShown] = useState(FIRST_ROWS);
  const { list, focusRow } = useRowFocus();

  useEffect(() => {
    refresh().catch(() => {});
  }, [refresh]);

  const known = files.slice(0, MAX_RECENT_FILES);
  const rows = known.slice(0, shown);
  const folders = shortFolders(known.map((file) => file.path));

  function showMore() {
    setShown(rows.length + MORE_ROWS);
    focusRow({ row: rows.length, buttons: ["open"], onEmpty: focusPage });
  }

  async function removeRow(row: number) {
    await remove(rows[row].path);
    focusRow({ row, buttons: ["remove"], onEmpty: focusPage });
  }

  return (
    <section
      aria-labelledby={headingId}
      className="border-t border-[var(--color-border)] pt-6"
    >
      <h2 id={headingId} className="mb-2 text-lg font-semibold">
        {t("recent_heading")}
      </h2>
      {rows.length === 0 ? (
        <p className="k-caption">{t("no_recent")}</p>
      ) : (
        <ul ref={list}>
          {rows.map((file, i) => (
            <FileRow
              key={file.path}
              path={file.path}
              folder={folders[i]}
              onOpen={() => void openPaths([file.path])}
              onRemove={() => void removeRow(i)}
            />
          ))}
        </ul>
      )}
      {rows.length < known.length && (
        <Button variant="outline" className="mt-3" onClick={showMore}>
          {t("show_more")}
        </Button>
      )}
    </section>
  );
}
