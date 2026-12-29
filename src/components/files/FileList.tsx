import { useState } from "react";
import { ArrowDown, ArrowUp, GripVertical } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { fileName, shortFolders } from "@/lib/filePath";
import { FileRow } from "./FileRow";
import type { ListedFile } from "./useFileList";
import { UnsavedNote } from "./UnsavedNote";
import { useRowDrag } from "./useRowDrag";
import { useRowFocus, type RowButton } from "./useRowFocus";

interface FileListProps {
  files: readonly ListedFile[];
  onRemove: (id: string) => void;
  /** With it the order counts: each row has a number, a grip, "Up" and "Down". */
  onMove?: (id: string, to: number) => void;
  /** Takes the focus when the last row goes. */
  onEmpty: () => void;
}

/** The files that a tool works on. */
export function FileList({ files, onRemove, onMove, onEmpty }: FileListProps) {
  const { t } = useTranslation("common");
  const { list, focusRow } = useRowFocus();
  const [place, setPlace] = useState("");
  const { drag, gripProps } = useRowDrag(list, moveRow);
  const folders = shortFolders(files.map((file) => file.path));
  if (files.length === 0) return null;

  function moveRow(row: number, to: number) {
    onMove?.(files[row].id, to);
    const name = fileName(files[row].path);
    setPlace(t("file_list.place", { name, place: to + 1, total: files.length }));
  }

  /** The focus goes with the row. A row at the end has only the other button. */
  function step(row: number, button: "up" | "down") {
    const to = button === "up" ? row - 1 : row + 1;
    const buttons: RowButton[] = button === "up" ? ["up", "down"] : ["down", "up"];
    moveRow(row, to);
    focusRow({ row: to, buttons, onEmpty });
  }

  function removeRow(row: number) {
    onRemove(files[row].id);
    focusRow({ row, buttons: ["remove"], onEmpty });
  }

  function lineOf(row: number): "before" | "after" | undefined {
    if (drag === null || drag.slot === drag.row || drag.slot === drag.row + 1) return undefined;
    if (drag.slot === row) return "before";
    return drag.slot === files.length && row === files.length - 1 ? "after" : undefined;
  }

  return (
    <div>
      <ul ref={list} className="border-t border-[var(--color-border)]">
        {files.map((file, row) => (
          <FileRow
            key={file.id}
            path={file.path}
            folder={folders[row]}
            onRemove={() => removeRow(row)}
            isDragged={drag?.row === row}
            dropLine={lineOf(row)}
            note={
              file.docId !== undefined && (
                <UnsavedNote
                  docId={file.docId}
                  name={fileName(file.path)}
                  onSaved={() => focusRow({ row, buttons: ["remove"], onEmpty })}
                />
              )
            }
            lead={
              onMove && (
                <RowPlace
                  number={row + 1}
                  gripProps={files.length > 1 ? gripProps(row) : undefined}
                />
              )
            }
          >
            {onMove && files.length > 1 && (
              <MoveButtons
                name={fileName(file.path)}
                isFirst={row === 0}
                isLast={row === files.length - 1}
                onStep={(button) => step(row, button)}
              />
            )}
          </FileRow>
        ))}
      </ul>
      {onMove && (
        <p className="k-sr-only" aria-live="polite">
          {place}
        </p>
      )}
    </div>
  );
}

interface RowPlaceProps {
  number: number;
  gripProps?: ReturnType<ReturnType<typeof useRowDrag>["gripProps"]>;
}

/** The place of the row, and the grip for the pointer. The keyboard has "Up"
 * and "Down". */
function RowPlace({ number, gripProps }: RowPlaceProps) {
  const { t } = useTranslation("common");
  return (
    <span className="flex shrink-0 items-center gap-1">
      {gripProps && (
        <span
          {...gripProps}
          data-row-grip=""
          title={t("file_list.drag")}
          className="flex h-8 w-6 cursor-grab touch-none items-center justify-center text-[var(--color-text-muted)] active:cursor-grabbing"
        >
          <GripVertical className="h-4 w-4" aria-hidden="true" />
        </span>
      )}
      <span className="k-caption min-w-6 text-right tabular-nums">{number}</span>
    </span>
  );
}

interface MoveButtonsProps {
  name: string;
  isFirst: boolean;
  isLast: boolean;
  onStep: (button: "up" | "down") => void;
}

function MoveButtons({ name, isFirst, isLast, onStep }: MoveButtonsProps) {
  const { t } = useTranslation("common");
  return (
    // Each button has its own column, so "Down" stays in place in the first row.
    <span className="grid shrink-0 grid-cols-[2rem_2rem]">
      {!isFirst && (
        <Button
          variant="ghost"
          size="icon"
          data-row-button="up"
          aria-label={t("file_list.up_named", { name })}
          title={t("file_list.up")}
          onClick={() => onStep("up")}
        >
          <ArrowUp className="h-4 w-4" aria-hidden="true" />
        </Button>
      )}
      {!isLast && (
        <Button
          variant="ghost"
          size="icon"
          className="col-start-2"
          data-row-button="down"
          aria-label={t("file_list.down_named", { name })}
          title={t("file_list.down")}
          onClick={() => onStep("down")}
        >
          <ArrowDown className="h-4 w-4" aria-hidden="true" />
        </Button>
      )}
    </span>
  );
}
