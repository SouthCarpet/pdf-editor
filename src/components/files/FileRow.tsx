import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { fileName, splitName } from "@/lib/filePath";

interface FileRowProps {
  path: string;
  /** The short folder, from `shortFolders` of the whole list. */
  folder: string;
  /** The name opens the file. Without it the name is a text. */
  onOpen?: () => void;
  /** Takes the row out of the list. The file on the disk stays. */
  onRemove: () => void;
}

/** One file in a list: its name, its short folder and "Remove from list". */
export function FileRow({ path, folder, onOpen, onRemove }: FileRowProps) {
  const { t } = useTranslation("common");
  const name = fileName(path);
  return (
    // relative: the hidden name of `FileLabel` stays inside the row.
    <li className="relative flex min-h-[var(--control-h)] items-center gap-3 border-b border-[var(--color-border)] py-1">
      {onOpen ? (
        <button
          type="button"
          data-row-button="open"
          className="k-list-item min-w-0 flex-1 rounded-md px-2 py-1"
          title={path}
          onClick={onOpen}
        >
          <FileLabel name={name} folder={folder} />
        </button>
      ) : (
        <div className="min-w-0 flex-1 px-2 py-1" title={path}>
          <FileLabel name={name} folder={folder} />
        </div>
      )}
      <Button
        variant="ghost"
        size="sm"
        className="shrink-0"
        data-row-button="remove"
        aria-label={t("file_list.remove_named", { name })}
        onClick={onRemove}
      >
        {t("file_list.remove")}
      </Button>
    </li>
  );
}

/** A long name shows its start and its end, so the extension stays in view. A
 * screen reader gets the name in one piece, with a pause before the folder. */
function FileLabel({ name, folder }: { name: string; folder: string }) {
  const [start, end] = splitName(name);
  return (
    <>
      <span className="k-sr-only">{folder ? `${name}, ${folder}` : name}</span>
      <span aria-hidden="true" className="flex">
        <span className="overflow-hidden text-ellipsis whitespace-pre">{start}</span>
        <span className="shrink-0 whitespace-pre">{end}</span>
      </span>
      <span aria-hidden="true" className="k-caption block truncate">{folder}</span>
    </>
  );
}
