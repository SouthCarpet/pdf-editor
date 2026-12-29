import { describe, expect, it } from "vitest";
import { columnsFor, landingAt, offsetToShow, ROW_HEIGHT, scrollStep, shownCards } from "../gridLayout";

describe("the grid of pages", () => {
  // Call 19: at least 12 pages at 1440 x 900. The bars above and below the grid
  // take 280 pixels there (measured in the built interface).
  it("shows at least 12 whole cards in a window of 1440 x 900", () => {
    expect(columnsFor(1440) * Math.floor(620 / ROW_HEIGHT)).toBeGreaterThanOrEqual(12);
  });

  it.each([
    [1440, 8],
    [900, 5],
    [352, 2],
    [351, 1],
    [0, 1],
  ])("puts %i pixels into %i columns", (width, columns) => {
    expect(columnsFor(width)).toBe(columns);
  });

  it("keeps two rows above and below the ones in view", () => {
    expect(shownCards(0, 620, 8, 1000)).toEqual({ first: 0, end: 40 });
    expect(shownCards(10 * ROW_HEIGHT, 620, 8, 1000)).toEqual({ first: 64, end: 120 });
    expect(shownCards(0, 620, 8, 13)).toEqual({ first: 0, end: 13 });
    // A shorter list after an Undo, before the browser moves the scroll offset.
    expect(shownCards(10 * ROW_HEIGHT, 620, 8, 13)).toEqual({ first: 13, end: 13 });
  });

  // 13 cards in rows of 8, 800 pixels wide.
  it.each([
    ["before the first card", { x: 10, y: 10 }, { slot: 0, row: 0, column: 0 }],
    ["after the first half of a card", { x: 160, y: 10 }, { slot: 2, row: 0, column: 2 }],
    ["at the end of a row", { x: 790, y: 10 }, { slot: 8, row: 0, column: 8 }],
    ["at the start of the next row", { x: 10, y: ROW_HEIGHT + 5 }, { slot: 8, row: 1, column: 0 }],
    ["after the last card", { x: 790, y: ROW_HEIGHT + 5 }, { slot: 13, row: 1, column: 5 }],
    ["under the last row", { x: 110, y: 9 * ROW_HEIGHT }, { slot: 9, row: 1, column: 1 }],
    ["above the grid", { x: -5, y: -50 }, { slot: 0, row: 0, column: 0 }],
  ])("lands %s", (_name, point, expected) => {
    expect(landingAt(point, 800, 8, 13)).toEqual(expected);
  });

  it("scrolls only when the row of a card is not in view as a whole", () => {
    expect(offsetToShow(0, 8, 0, 620)).toBeNull();
    expect(offsetToShow(8, 8, 0, 620)).toBeNull();
    expect(offsetToShow(16, 8, 0, 620)).toBe(3 * ROW_HEIGHT - 620);
    expect(offsetToShow(0, 8, 500, 620)).toBe(0);
  });

  it("scrolls under a held page only near an edge, and faster at the edge", () => {
    expect(scrollStep(300, 620)).toBe(0);
    expect(scrollStep(28, 620)).toBe(-14);
    expect(scrollStep(-90, 620)).toBe(-28);
    expect(scrollStep(620, 620)).toBe(28);
  });
});
