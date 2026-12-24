// A listbox that draws only the rows in view, so a list of hundreds of fonts
// opens at once. The parent has the focus and the active row; it names the
// active row to a screen reader with `optionId`.
import { useLayoutEffect, useRef, useState, type HTMLAttributes } from "react";
import { isOption, optionId, type ListRow } from "@/lib/optionList";
import { cn } from "@/lib/utils";

const ROW_HEIGHT = 32;
/** Rows drawn above and below the part in view. */
const SPARE_ROWS = 3;

interface OptionListProps extends Omit<HTMLAttributes<HTMLDivElement>, "onScroll"> {
  id: string;
  "aria-label": string;
  rows: readonly ListRow[];
  activeKey: string | null;
  /** The height of the list, in rows. */
  visibleRows: number;
  onPick: (key: string) => void;
}

/** The scroll position that shows the row, with the least movement. The first
 * time the row goes to the middle. */
function scrollFor(row: number, rowCount: number, height: number, now: number | null): number {
  const top = row * ROW_HEIGHT;
  const wanted =
    now === null
      ? top - (height - ROW_HEIGHT) / 2
      : Math.max(top + ROW_HEIGHT - height, Math.min(now, top));
  return Math.max(0, Math.min(wanted, rowCount * ROW_HEIGHT - height));
}

export function OptionList({ id, rows, activeKey, visibleRows, onPick, className, ...rest }: OptionListProps) {
  const box = useRef<HTMLDivElement>(null);
  const opened = useRef(false);
  const [scrollTop, setScrollTop] = useState(0);
  const activeRow = rows.findIndex((row) => row.key === activeKey);

  useLayoutEffect(() => {
    const element = box.current;
    if (element === null || activeRow < 0) return;
    const height = element.clientHeight || visibleRows * ROW_HEIGHT;
    element.scrollTop = scrollFor(activeRow, rows.length, height, opened.current ? element.scrollTop : null);
    opened.current = true;
    setScrollTop(element.scrollTop);
  }, [activeRow, rows.length, visibleRows]);

  const first = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - SPARE_ROWS);
  const drawn = rows.slice(first, first + visibleRows + 2 * SPARE_ROWS + 1);
  const options = rows.filter(isOption);

  return (
    <div
      ref={box}
      id={id}
      role="listbox"
      className={cn("relative min-h-0 overflow-y-auto outline-none", className)}
      style={{ height: Math.min(rows.length, visibleRows) * ROW_HEIGHT }}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
      {...rest}
    >
      <div role="presentation" style={{ height: rows.length * ROW_HEIGHT }} />
      {drawn.map((row, at) => {
        const place = { top: (first + at) * ROW_HEIGHT, height: ROW_HEIGHT };
        return isOption(row) ? (
          <div
            key={row.key}
            id={optionId(id, row.key)}
            role="option"
            aria-selected={row.selected}
            aria-setsize={options.length}
            aria-posinset={options.indexOf(row) + 1}
            className={cn("k-option absolute inset-x-0 cursor-pointer", row.key === activeKey && "is-active")}
            style={place}
            // The search field or the list keeps the focus.
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => onPick(row.key)}
          >
            <span className="truncate" style={row.style}>
              {row.label}
            </span>
          </div>
        ) : (
          <div
            key={row.key}
            role="presentation"
            className="k-label absolute inset-x-0 flex items-end px-[var(--space-3)] pb-1"
            style={place}
          >
            {row.heading}
          </div>
        );
      })}
    </div>
  );
}
