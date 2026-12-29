import { useEffect, useRef, useState, type ReactNode } from "react";
import { TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useOpenFiles } from "@/components/opening/openFilesContext";
import { Button } from "@/components/ui/button";
import { hasExtension } from "@/lib/fileOpening";
import { fileName } from "@/lib/filePath";
import { pickPaths } from "@/tauri/bridge";

/** What a place takes, and what it says about other files. */
export interface FileKinds {
  /** The extensions, in small letters and without the dot. */
  accept?: string[];
  /** The name of these files in the window of Windows. */
  kindName?: string;
  /** What to do with a file of another type. */
  refusal?: string;
}

interface Props extends FileKinds {
  multiple?: boolean;
  onFiles: (paths: string[]) => void;
  children?: ReactNode;
}

const PDF = ["pdf"];

/** The place where a page takes files: a button, and every drop on the window
 * while the page is open. Windows gives a drop to `OpenFilesProvider`, never to
 * an element of the page. A file that does not fit gets a message. */
export function FileDropzone({
  multiple = true,
  accept = PDF,
  kindName = "PDF",
  refusal,
  onFiles,
  children,
}: Props) {
  const { t } = useTranslation("common");
  const { takeDrops } = useOpenFiles();
  const [notes, setNotes] = useState<string[]>([]);

  function take(paths: string[]) {
    const fitting = paths.filter((path) => hasExtension(path, accept));
    const refused = paths.filter((path) => !hasExtension(path, accept));
    const taken = multiple ? fitting : fitting.slice(0, 1);
    const next: string[] = [];
    if (refused.length > 0) {
      const count = t("file_list.refused", { count: refused.length, name: fileName(refused[0]) });
      next.push(`${count} ${refusal ?? t("file_list.only_pdf")}`);
    }
    if (taken.length < fitting.length) {
      next.push(t("file_list.one_at_a_time", { name: fileName(taken[0]) }));
    }
    setNotes(next);
    if (taken.length > 0) onFiles(taken);
  }

  // A drop comes from outside React: it needs the `take` of the last draw.
  const latest = useRef(take);
  useEffect(() => {
    latest.current = take;
  });
  useEffect(() => takeDrops((paths) => latest.current(paths)), [takeDrops]);

  async function pick() {
    const selected = await pickPaths({
      multiple,
      filters: [{ name: kindName, extensions: accept }],
    });
    if (selected.length > 0) take(selected);
  }

  return (
    <div className="space-y-3">
      <div className="k-drop-zone min-h-40">
        {children ?? (
          <p data-testid="dropzone-placeholder" className="k-drop-hint">
            {t("drop_files")}
          </p>
        )}
        <Button variant="outline" onClick={pick}>
          {t("open")}
        </Button>
      </div>
      {notes.length > 0 && (
        <div role="status" className="k-alert k-alert--warning">
          <TriangleAlert className="k-alert-icon h-4 w-4" aria-hidden="true" />
          <div className="k-alert-body [overflow-wrap:anywhere]">
            {notes.map((note) => (
              <p key={note}>{note}</p>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
