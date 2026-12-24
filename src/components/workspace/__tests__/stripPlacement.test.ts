// Where the bar of a selected text goes (plan 177 A4, step 7): under the item,
// over it when there is no room, and always inside the visible part of the
// page. All numbers are pixels from the corner of the page.
import { describe, expect, it } from "vitest";
import { placeStrip } from "../stripPlacement";

const VISIBLE = { left: 0, top: 0, right: 400, bottom: 600 };
const STRIP = { width: 300, height: 100 };

describe("placeStrip", () => {
  it("puts the bar under the item", () => {
    const item = { x: 50, y: 100, width: 80, height: 20 };
    expect(placeStrip(item, STRIP, VISIBLE)).toEqual({ left: 50, top: 126 });
  });

  it("puts the bar over an item at the bottom", () => {
    const item = { x: 50, y: 560, width: 80, height: 20 };
    expect(placeStrip(item, STRIP, VISIBLE)).toEqual({ left: 50, top: 454 });
  });

  it("moves the bar left for an item at the right edge", () => {
    const item = { x: 380, y: 100, width: 80, height: 20 };
    expect(placeStrip(item, STRIP, VISIBLE)).toEqual({ left: 92, top: 126 });
  });

  it("keeps the bar in the part of a big page that the viewer shows", () => {
    const item = { x: 900, y: 1500, width: 80, height: 20 };
    const scrolled = { left: 500, top: 1000, right: 900, bottom: 1600 };
    expect(placeStrip(item, STRIP, scrolled)).toEqual({ left: 592, top: 1394 });
  });

  it.each([
    { half: "upper", y: 70, top: 92 },
    { half: "lower", y: 110, top: 8 },
  ])("goes to the far edge for an item in the $half half of a low viewer", ({ y, top }) => {
    const item = { x: 50, y, width: 80, height: 20 };
    expect(placeStrip(item, STRIP, { ...VISIBLE, bottom: 200 })).toEqual({ left: 50, top });
  });

  it("stays inside when the item fills the visible part", () => {
    const item = { x: -100, y: -100, width: 900, height: 900 };
    expect(placeStrip(item, STRIP, VISIBLE)).toEqual({ left: 8, top: 8 });
  });

  it("shows the top of a bar that is higher than the viewer", () => {
    const item = { x: 50, y: 100, width: 80, height: 20 };
    expect(placeStrip(item, { width: 300, height: 900 }, VISIBLE)).toEqual({ left: 50, top: 8 });
  });
});
