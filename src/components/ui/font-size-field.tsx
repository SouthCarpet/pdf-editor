// The size of a text: minus and plus, a field for any size, and a list of the
// usual sizes.
import { useId, useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown, Minus, Plus } from "lucide-react";
import { DraftInput } from "@/components/ui/draft-input";
import { OptionList } from "@/components/ui/option-list";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { movedIndex, optionId } from "@/lib/optionList";
import { clampSize, formatSize, MAX_SIZE_PT, MIN_SIZE_PT, parseSize, SIZE_CHOICES } from "@/lib/textSize";

interface FontSizeFieldProps {
  value: number;
  onChange: (size: number) => void;
}

export function FontSizeField({ value, onChange }: FontSizeFieldProps) {
  const { t, i18n } = useTranslation("workspace");
  const [open, setOpen] = useState(false);

  function commit(text: string) {
    const size = parseSize(text);
    if (size !== null && size !== value) onChange(size);
  }

  return (
    <div className="flex items-center gap-1">
      <div className="k-stepper">
        <button
          type="button"
          aria-label={t("pending_annotation.size_decrease")}
          title={t("pending_annotation.size_decrease")}
          disabled={value <= MIN_SIZE_PT}
          onClick={() => onChange(clampSize(Math.ceil(value) - 1))}
          className="k-btn k-btn-secondary grid place-items-center"
        >
          <Minus className="h-4 w-4" aria-hidden="true" />
        </button>
        <button
          type="button"
          aria-label={t("pending_annotation.size_increase")}
          title={t("pending_annotation.size_increase")}
          disabled={value >= MAX_SIZE_PT}
          onClick={() => onChange(clampSize(Math.floor(value) + 1))}
          className="k-btn k-btn-secondary -ml-px grid place-items-center"
        >
          <Plus className="h-4 w-4" aria-hidden="true" />
        </button>
      </div>
      <div className="flex">
        <DraftInput
          inputMode="decimal"
          aria-label={t("pending_annotation.size_label")}
          title={t("pending_annotation.size_label")}
          value={formatSize(value, i18n.language)}
          onCommit={commit}
          className="k-input w-14 rounded-r-none px-1 text-center tabular-nums"
        />
        <Popover open={open} onOpenChange={setOpen}>
          <PopoverTrigger asChild>
            <button
              type="button"
              aria-label={t("pending_annotation.size_list")}
              title={t("pending_annotation.size_list")}
              className="k-btn k-btn-secondary -ml-px grid w-7 place-items-center rounded-l-none px-0"
            >
              <ChevronDown className="h-4 w-4" aria-hidden="true" />
            </button>
          </PopoverTrigger>
          <PopoverContent align="end" collisionPadding={8} className="w-24 p-1">
            <SizeList
              value={value}
              onPick={(size) => {
                setOpen(false);
                if (size !== value) onChange(size);
              }}
            />
          </PopoverContent>
        </Popover>
      </div>
    </div>
  );
}

function SizeList({ value, onPick }: { value: number; onPick: (size: number) => void }) {
  const { t, i18n } = useTranslation("workspace");
  const listId = useId();
  // A size between two rows starts at the next bigger one.
  const [active, setActive] = useState(() => {
    const at = SIZE_CHOICES.findIndex((size) => size >= value);
    return at === -1 ? SIZE_CHOICES.length - 1 : at;
  });
  const activeKey = String(SIZE_CHOICES[active]);

  function onKeyDown(event: KeyboardEvent) {
    const next = movedIndex(event.key, active, SIZE_CHOICES.length);
    if (next === null && event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    event.stopPropagation();
    if (next === null) onPick(SIZE_CHOICES[active]);
    else setActive(next);
  }

  return (
    <OptionList
      id={listId}
      aria-label={t("pending_annotation.size_label")}
      tabIndex={0}
      aria-activedescendant={optionId(listId, activeKey)}
      onKeyDown={onKeyDown}
      rows={SIZE_CHOICES.map((size) => ({
        key: String(size),
        label: formatSize(size, i18n.language),
        selected: size === value,
      }))}
      activeKey={activeKey}
      visibleRows={8}
      onPick={(key) => onPick(Number(key))}
    />
  );
}
