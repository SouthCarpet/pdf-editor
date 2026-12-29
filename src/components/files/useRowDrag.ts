import { useState, type PointerEvent, type RefObject } from "react";

interface Drag {
  row: number;
  /** The row before which the file lands. The number of rows means the end. */
  slot: number;
}

/** Moves a row with the pointer. The window takes the drag events of HTML for
 * files from Windows (`dragDropEnabled`), so a list cannot use them. */
export function useRowDrag(
  list: RefObject<HTMLUListElement | null>,
  onDrop: (row: number, to: number) => void,
) {
  const [drag, setDrag] = useState<Drag | null>(null);

  function slotAt(y: number): number {
    const rows = Array.from(list.current?.children ?? []);
    return rows.filter((row) => {
      const { top, height } = row.getBoundingClientRect();
      return top + height / 2 < y;
    }).length;
  }

  const gripProps = (row: number) => ({
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      if (event.button !== 0) return;
      event.preventDefault();
      event.currentTarget.setPointerCapture(event.pointerId);
      setDrag({ row, slot: row });
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      if (drag === null) return;
      const slot = slotAt(event.clientY);
      setDrag({ row, slot });
      // A long list goes on under the pointer.
      const next = list.current?.children[slot > drag.slot ? slot : slot - 1];
      next?.scrollIntoView({ block: "nearest" });
    },
    onPointerUp: (event: PointerEvent<HTMLElement>) => {
      if (drag === null) return;
      setDrag(null);
      const slot = slotAt(event.clientY);
      const to = slot > row ? slot - 1 : slot;
      if (to !== row) onDrop(row, to);
    },
    onPointerCancel: () => setDrag(null),
  });

  return { drag, gripProps };
}
