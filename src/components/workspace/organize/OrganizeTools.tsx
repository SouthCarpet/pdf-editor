import { useState, type FormEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowDownUp,
  ArrowLeft,
  ArrowRight,
  Copy,
  FileInput,
  FilePlus,
  RefreshCw,
  RotateCcw,
  RotateCw,
  Trash2,
  Undo2,
  type LucideIcon,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { OrganizeState } from "../tools/organizeModel";

export interface ToolActions {
  rotate: (delta: 90 | 180 | 270) => void;
  duplicate: () => void;
  deleteOrPutBack: () => void;
  moveBy: (step: number) => void;
  moveTo: (place: number) => void;
  insertBlank: () => void;
  insertFromPdf: () => void;
  reverse: () => void;
}

/** After the last tool of a group. A line there would stay alone at the end of
 * a row when the next group goes into the row below. */
const GROUP_END = "mr-5";

interface ToolButtonProps {
  icon: LucideIcon;
  className?: string;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}

function ToolButton({ icon: Icon, className, disabled, onClick, children }: ToolButtonProps) {
  return (
    <Button variant="ghost" disabled={disabled} onClick={onClick} className={cn("gap-1.5 px-2", className)}>
      <Icon className="size-4 shrink-0" aria-hidden="true" />
      {children}
    </Button>
  );
}

/** The place in the new file, for a move over many pages. */
function MoveTo({ disabled, last, onMove }: { disabled: boolean; last: number; onMove: (place: number) => void }) {
  const { t } = useTranslation("tools");
  const [text, setText] = useState("");
  const place = Number(text);
  const isPlace = Number.isInteger(place) && place >= 1 && place <= last;

  function submit(event: FormEvent) {
    event.preventDefault();
    if (isPlace) onMove(place);
  }

  return (
    <form className={cn("flex items-center gap-1.5 px-2", GROUP_END)} onSubmit={submit}>
      <label className="flex items-center gap-1.5">
        {t("organize.move_to")}
        <input
          className="k-input w-20 tabular-nums"
          inputMode="numeric"
          value={text}
          placeholder={last > 0 ? `1-${last}` : ""}
          disabled={disabled}
          onChange={(event) => setText(event.target.value)}
        />
      </label>
      <Button type="submit" variant="outline" disabled={disabled || !isPlace}>
        {t("organize.move")}
      </Button>
    </form>
  );
}

/** The tools for the selected pages, and the ones for the whole document. */
export function OrganizeTools({ org, actions }: { org: OrganizeState; actions: ToolActions }) {
  const { t } = useTranslation(["tools", "common"]);
  const isEmpty = org.selectedIds.length === 0;
  const selected = new Set(org.selectedIds);
  const kept = org.pages.filter((page) => !page.deleted).length;
  const areDeleted =
    !isEmpty && org.pages.every((page) => page.deleted || !selected.has(page.id));
  return (
    <div
      role="group"
      aria-label={t("organize.tools_label")}
      className="flex shrink-0 flex-wrap items-center gap-y-1 border-b border-[var(--color-border)] bg-[var(--color-background)] px-2 py-1 text-[length:var(--text-sm)]"
    >
      <ToolButton icon={RotateCcw} disabled={isEmpty} onClick={() => actions.rotate(270)}>
        {t("organize.rotate_left")}
      </ToolButton>
      <ToolButton icon={RotateCw} disabled={isEmpty} onClick={() => actions.rotate(90)}>
        {t("organize.rotate_right")}
      </ToolButton>
      <ToolButton icon={RefreshCw} disabled={isEmpty} onClick={() => actions.rotate(180)}>
        {t("organize.rotate_180")}
      </ToolButton>
      <ToolButton icon={Copy} disabled={isEmpty} onClick={actions.duplicate}>
        {t("organize.duplicate")}
      </ToolButton>
      {/* One button for both, so that it keeps the focus. */}
      <ToolButton
        icon={areDeleted ? Undo2 : Trash2}
        className={GROUP_END}
        disabled={isEmpty}
        onClick={actions.deleteOrPutBack}
      >
        {areDeleted ? t("organize.put_back") : t("organize.delete")}
      </ToolButton>
      <ToolButton icon={ArrowLeft} disabled={isEmpty} onClick={() => actions.moveBy(-1)}>
        {t("organize.move_earlier")}
      </ToolButton>
      <ToolButton icon={ArrowRight} disabled={isEmpty} onClick={() => actions.moveBy(1)}>
        {t("organize.move_later")}
      </ToolButton>
      <MoveTo disabled={isEmpty || kept === 0} last={kept} onMove={actions.moveTo} />
      <ToolButton icon={FilePlus} onClick={actions.insertBlank}>
        {t("organize.insert_blank_page")}
      </ToolButton>
      <ToolButton icon={FileInput} onClick={actions.insertFromPdf}>
        {t("organize.insert_from_pdf")}
      </ToolButton>
      <ToolButton icon={ArrowDownUp} disabled={org.pages.length < 2} onClick={actions.reverse}>
        {t("organize.reverse")}
      </ToolButton>
    </div>
  );
}
