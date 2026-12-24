// The rows of a listbox and its keys, for `OptionList` and the controls that
// have the focus while the list is open.
import type { CSSProperties, ReactNode } from "react";

const PAGE_ROWS = 8;

interface HeadingRow {
  key: string;
  heading: string;
}

export interface OptionRow {
  key: string;
  label: ReactNode;
  /** The row has the current value. */
  selected: boolean;
  style?: CSSProperties;
}

export type ListRow = HeadingRow | OptionRow;

export function isOption(row: ListRow): row is OptionRow {
  return "label" in row;
}

export function optionId(listId: string, key: string): string {
  return `${listId}-${key.replace(/\s/g, "_")}`;
}

function targetOf(key: string, from: number, count: number): number | null {
  switch (key) {
    case "ArrowDown":
      return from + 1;
    case "ArrowUp":
      return from - 1;
    case "PageDown":
      return from + PAGE_ROWS;
    case "PageUp":
      return from - PAGE_ROWS;
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}

/** The option that a key moves to, or `null` for a key that moves nothing. */
export function movedIndex(key: string, from: number, count: number): number | null {
  const target = targetOf(key, from, count);
  return target === null ? null : Math.max(0, Math.min(count - 1, target));
}
