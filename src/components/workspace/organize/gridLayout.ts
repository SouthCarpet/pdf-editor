// The geometry of the grid of pages: cards of one size in rows that fill the
// width. Pure, so each size of a window can be a test.

/** The place for the picture of a page. An A4 page fills it. */
export const PICTURE_BOX = { width: 152, height: 215 } as const;
const CELL_MIN_WIDTH = 176;
/** Picture, two lines of text and the padding of the card. */
export const ROW_HEIGHT = 274;
/** Rows above and below the visible ones that stay in the page. */
const OVERSCAN_ROWS = 2;
/** Near an edge of the grid a dragged page scrolls it. */
const EDGE = 56;
const FASTEST_STEP = 28;

export interface Point {
  x: number;
  y: number;
}

export interface GridSize {
  width: number;
  height: number;
}

export function columnsFor(width: number): number {
  return Math.max(1, Math.floor(width / CELL_MIN_WIDTH));
}

export function rowsFor(count: number, columns: number): number {
  return Math.ceil(count / columns);
}

/** The cards from `first` to before `end` that belong into the page. */
export function shownCards(
  scrollTop: number,
  height: number,
  columns: number,
  count: number,
): { first: number; end: number } {
  const firstRow = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN_ROWS);
  const endRow = Math.ceil((scrollTop + height) / ROW_HEIGHT) + OVERSCAN_ROWS;
  return { first: Math.min(count, firstRow * columns), end: Math.min(count, endRow * columns) };
}

export interface Landing {
  /** The place before which the pages land. The number of cards means the end. */
  slot: number;
  /** The row and the column where the line stands: the end of a row and the
   * start of the next one are one slot. */
  row: number;
  column: number;
}

/** Where a page lands at `point` of the scrolled content. */
export function landingAt(point: Point, width: number, columns: number, count: number): Landing {
  const lastRow = Math.max(0, rowsFor(count, columns) - 1);
  const row = Math.min(lastRow, Math.max(0, Math.floor(point.y / ROW_HEIGHT)));
  const cards = Math.min(columns, count - row * columns);
  const column = Math.min(cards, Math.max(0, Math.round((point.x / width) * columns)));
  return { slot: row * columns + column, row, column };
}

/** The scroll offset that shows the whole row of a card, or null when it does. */
export function offsetToShow(
  index: number,
  columns: number,
  scrollTop: number,
  height: number,
): number | null {
  const top = Math.floor(index / columns) * ROW_HEIGHT;
  if (top < scrollTop) return top;
  const bottom = top + ROW_HEIGHT;
  return bottom > scrollTop + height ? Math.max(0, bottom - height) : null;
}

/** How far the grid scrolls in one frame while a page is held at `y`. */
export function scrollStep(y: number, height: number): number {
  const depth = y < EDGE ? y - EDGE : Math.max(0, y - (height - EDGE));
  const share = Math.max(-1, Math.min(1, depth / EDGE));
  return Math.round(share * FASTEST_STEP);
}
