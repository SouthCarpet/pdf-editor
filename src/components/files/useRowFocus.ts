import { useEffect, useRef, useState } from "react";

/** A button of a row, as `data-row-button` names it. */
export type RowButton = "open" | "remove" | "up" | "down";

interface Target {
  row: number;
  /** The first of these buttons that the row has. */
  buttons: RowButton[];
  onEmpty: () => void;
}

/** Keeps the focus in a list of files whose rows come, move and go. Call
 * `focusRow` after the change of the list. A row past the end means the last
 * row, and a list with no rows calls `onEmpty`. */
export function useRowFocus() {
  const list = useRef<HTMLUListElement>(null);
  const [target, setTarget] = useState<Target | null>(null);

  useEffect(() => {
    if (target === null) return;
    const rows = list.current?.children ?? [];
    const row = rows[Math.min(target.row, rows.length - 1)];
    if (row === undefined) {
      target.onEmpty();
      return;
    }
    const buttons = target.buttons.map((name) =>
      row.querySelector<HTMLElement>(`[data-row-button="${name}"]`),
    );
    buttons.find((button) => button !== null)?.focus();
  }, [target]);

  return { list, focusRow: setTarget };
}
