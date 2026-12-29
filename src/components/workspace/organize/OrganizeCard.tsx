import type { CSSProperties, PointerEvent } from "react";
import type * as pdfjs from "pdfjs-dist";
import { useTranslation } from "react-i18next";
import { Check, Copy, FileInput, FilePlus, RotateCw, Trash2 } from "lucide-react";
import { cn } from "@/lib/utils";
import { PdfViewer } from "../PdfViewer";
import type { PageEntry } from "../tools/organizeModel";
import { cardText } from "./cardText";
import { PICTURE_BOX } from "./gridLayout";

/** The keys that are held while the mouse picks a page. */
export interface HeldKeys {
  shift: boolean;
  ctrl: boolean;
}

interface Props {
  pdf: pdfjs.PDFDocumentProxy;
  page: PageEntry;
  /** The place in the new file, from 1. Undefined for a deleted page. */
  place: number | undefined;
  domId: string;
  style: CSSProperties;
  selected: boolean;
  focused: boolean;
  /** The pointer moves this page now. */
  held: boolean;
  /** The place of the card and the number of cards, for a screen reader. */
  position: number;
  total: number;
  onPress: (event: PointerEvent, id: string) => void;
  onPick: (id: string, held: HeldKeys) => void;
}

function StateIcon({ page }: { page: PageEntry }) {
  const look = { className: "size-3.5 shrink-0", "aria-hidden": true } as const;
  if (page.deleted) return <Trash2 {...look} />;
  if (page.blank) return <FilePlus {...look} />;
  if (page.imported) return <FileInput {...look} />;
  return page.duplicate ? <Copy {...look} /> : <RotateCw {...look} />;
}

/** A page that this document has no picture of: a blank one or one from
 * another file. */
function EmptySheet({ page }: { page: PageEntry }) {
  const { width, height } = page.blank ?? { width: 595, height: 842 };
  const isTurned = page.rotation % 180 !== 0;
  return (
    <div
      className="flex max-h-full max-w-full items-center justify-center border border-[var(--color-border)] bg-[var(--color-surface-raised)]"
      style={{
        aspectRatio: isTurned ? `${height} / ${width}` : `${width} / ${height}`,
        [isTurned ? "width" : "height"]: "100%",
      }}
    >
      {page.imported && <FileInput className="size-6 text-[var(--color-text-muted)]" aria-hidden="true" />}
    </div>
  );
}

export function OrganizeCard({
  pdf,
  page,
  place,
  domId,
  style,
  selected,
  focused,
  held,
  position,
  total,
  onPress,
  onPick,
}: Props) {
  const { t } = useTranslation("tools");
  const text = cardText(t, page, place);
  return (
    <div
      id={domId}
      role="option"
      aria-selected={selected}
      aria-label={text.label}
      aria-posinset={position}
      aria-setsize={total}
      data-focused={focused || undefined}
      style={style}
      onPointerDown={(event) => onPress(event, page.id)}
      onClick={(event) => onPick(page.id, { shift: event.shiftKey, ctrl: event.ctrlKey || event.metaKey })}
      className={cn(
        "absolute flex cursor-default select-none flex-col items-center gap-1 rounded-[var(--radius-sm)] p-2 hover:bg-[var(--color-surface-hover)]",
        selected && "bg-[var(--color-accent-soft)] hover:bg-[var(--color-accent-soft)]",
        focused &&
          "group-focus-visible/grid:outline-2 group-focus-visible/grid:-outline-offset-2 group-focus-visible/grid:outline-[var(--color-focus)]",
        held && "opacity-50",
      )}
    >
      <div
        className={cn("paper-light flex shrink-0 items-center justify-center", page.deleted && "opacity-40")}
        style={PICTURE_BOX}
      >
        {page.originalIndex === null ? (
          <EmptySheet page={page} />
        ) : (
          <PdfViewer
            pdf={pdf}
            pageIndex={page.originalIndex}
            zoom={1}
            turn={page.rotation}
            fitBox={PICTURE_BOX}
            className="outline-1 outline-[var(--color-border)] bg-[var(--color-surface-raised)]"
          />
        )}
      </div>
      <div className="flex w-full items-center justify-center gap-1 text-[length:var(--text-md)] leading-5 tabular-nums">
        {selected && <Check className="size-4 shrink-0" aria-hidden="true" />}
        {text.place !== null && <span className="font-semibold">{text.place}</span>}
        {text.was && <span className="text-[var(--color-text-muted)]">{text.was}</span>}
      </div>
      {text.states.length > 0 && (
        <div className="flex w-full min-w-0 items-center justify-center gap-1 text-[length:var(--text-sm)] leading-4">
          <StateIcon page={page} />
          <span className="truncate" title={text.states.join(", ")}>{text.states.join(", ")}</span>
        </div>
      )}
    </div>
  );
}
