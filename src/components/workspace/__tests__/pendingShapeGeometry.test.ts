// Plan 177 A4 part S: where and how a new shape shows. The expected numbers are
// worked out by hand from the PDF page: a point (x, y) of a page box
// [100, 150, 500, 700] turned by 90 degrees is at (y - 150, x - 100) on the
// screen. The rules of the look (border inside the rectangle, a border of 1
// when the width is more than half of a side, no dash) are those of pdf.js,
// and `pendingShapes.disk.test.ts` proves them on a saved file.
import { describe, expect, it } from "vitest";
import { pageViewport } from "@/test/pageViewport";
import { shape, SHAPE_KINDS } from "@/test/shapeFixtures";
import { isShape, shapeBox, shapePaint, shapesOnPage } from "../pendingShapeGeometry";

const TURNED = pageViewport({ viewBox: [100, 150, 500, 700], turn: 90 });
const paths = (...args: Parameters<typeof shapePaint>) => shapePaint(...args)?.paths;

describe("the place on a page turned by 90 degrees with an offset page box", () => {
  it("draws a box around each quad of a highlight", () => {
    expect(paths(shape("highlight"), TURNED)).toEqual([
      "M150 100L150 220L190 220L190 100Z",
      "M110 100L110 160L130 160L130 100Z",
    ]);
  });

  it("draws a note as the square of 20 pt that the file holds", () => {
    expect(paths(shape("note"), TURNED)).toEqual(["M150.5 100.5L150.5 119.5L169.5 119.5L169.5 100.5Z"]);
    expect(shapePaint(shape("note"), TURNED)?.note).toEqual({
      icon: "comment",
      box: { x: 150, y: 100, width: 20, height: 20 },
    });
  });

  it("draws the border of a rectangle inside its rectangle", () => {
    expect(paths(shape("square"), TURNED)).toEqual(["M152 102L152 218L188 218L188 102Z"]);
  });

  it("draws the border of an ellipse inside its rectangle", () => {
    expect(paths(shape("circle"), TURNED)).toEqual([
      "M170 102A18 58 0 0 1 188 160A18 58 0 0 1 170 218A18 58 0 0 1 152 160A18 58 0 0 1 170 102Z",
    ]);
  });

  it("draws a line from end to end", () => {
    expect(paths(shape("line"), TURNED)).toEqual(["M150 100L190 220"]);
  });

  it("draws each stroke of an ink drawing", () => {
    expect(paths(shape("ink"), TURNED)).toEqual(["M150 100L190 160L160 220", "M170 110L180 130"]);
  });
});

// The page box is 400 x 550 pt. From (200, 300) to (320, 340) is 100 to 220 pt
// from its left side and 150 to 190 pt from its lower side.
it.each([
  [0, "M100 400L220 360"],
  [180, "M300 150L180 190"],
  [270, "M400 300L360 180"],
] as const)("places a line on a page turned by %d degrees with an offset page box", (turn, path) => {
  const viewport = pageViewport({ viewBox: [100, 150, 500, 700], turn });
  expect(paths(shape("line"), viewport)).toEqual([path]);
});

describe("the look", () => {
  it("scales the pen with the zoom, and draws at least one pixel", () => {
    const at = (scale: number) => shapePaint(shape("line"), pageViewport({ scale }))?.strokeWidth;
    expect([at(4), at(1), at(0.25)]).toEqual([12, 3, 1]);
  });

  it("puts the one opacity of the file on the fill and on the border", () => {
    expect(shapePaint(shape("circle"), TURNED)).toMatchObject({
      stroke: "rgb(0, 0, 255)",
      fill: "rgb(0, 255, 0)",
      opacity: 0.4,
      strokeWidth: 4,
    });
  });

  it("draws the border alone when there is no fill, with no opacity", () => {
    const paint = shapePaint(shape("square"), TURNED);
    expect(paint).toMatchObject({ stroke: "rgb(255, 0, 0)", opacity: 1 });
    expect(paint?.fill).toBeUndefined();
  });

  it("colours the page under a highlight, not over it", () => {
    expect(shapePaint(shape("highlight"), TURNED)).toMatchObject({
      fill: "rgb(255, 204, 0)",
      opacity: 0.5,
      multiply: true,
    });
  });

  it("draws a border of 1 when the width is more than half of a side", () => {
    const wide = shape("square", { rect: [200, 300, 320, 312], border_width: 7 });
    expect(shapePaint(wide, TURNED)).toMatchObject({
      strokeWidth: 1,
      paths: ["M150.5 100.5L150.5 219.5L161.5 219.5L161.5 100.5Z"],
    });
    expect(shapePaint({ ...wide, border_width: 6 }, TURNED)?.strokeWidth).toBe(6);
  });

  it("cuts an ink drawing at the box of its points", () => {
    expect(shapePaint(shape("ink"), TURNED)?.clip).toEqual({ x: 150, y: 100, width: 40, height: 120 });
  });

  it("draws a line and an ink stroke of width 0 with a pen of 1", () => {
    const at2 = pageViewport({ scale: 2 });
    expect(shapePaint(shape("line", { width: 0 }), at2)?.strokeWidth).toBe(2);
    expect(shapePaint(shape("ink", { width: 0 }), at2)?.strokeWidth).toBe(2);
  });

  it("draws no rectangle without a border and a fill", () => {
    expect(shapePaint(shape("square", { border_width: 0 }), TURNED)).toBeNull();
    const filled = shape("square", { border_width: 0, fill_color: [0, 0, 0, 1] });
    expect(shapePaint(filled, TURNED)?.paths).toEqual(["M150 100L150 220L190 220L190 100Z"]);
  });
});

describe("damaged input", () => {
  it.each([
    ["a highlight with no quads", shape("highlight", { quads: [] })],
    ["a highlight with a missing coordinate", shape("highlight", { quads: [[1, 2, 3, 4, 5, 6, 7, null]] })],
    ["a note with a missing coordinate", shape("note", { y: null })],
    ["a rectangle with a missing coordinate", shape("square", { rect: [1, null, 3, 4] })],
    ["an ellipse with a missing coordinate", shape("circle", { rect: [null, 2, 3, 4] })],
    ["a line with a missing coordinate", shape("line", { to: [null, 2] })],
    ["an ink drawing with no lines", shape("ink", { lines: [] })],
    ["an ink drawing with an empty line", shape("ink", { lines: [[]] })],
    ["an ink drawing with one point", shape("ink", { lines: [[[200, 300]]] })],
    ["a straight ink stroke", shape("ink", { lines: [[[200, 300], [320, 300]]] })],
    ["an ink drawing with a missing coordinate", shape("ink", { lines: [[[1, 2], [null, 4]]] })],
  ])("draws nothing for %s", (_name, damaged) => {
    expect(shapePaint(damaged, TURNED)).toBeNull();
  });

  it("gives a rectangle with swapped corners its normal box", () => {
    expect(shapeBox(shape("square", { rect: [320, 340, 200, 300] }))).toEqual([200, 300, 320, 340]);
  });
});

it("knows the six kinds, and takes the shapes of one page", () => {
  const all = SHAPE_KINDS.map((kind) => shape(kind));
  expect(all.every(isShape)).toBe(true);
  const text = { type: "free_text", page: 0, __clientId: "text" } as Parameters<typeof shapesOnPage>[0][0];
  const other = shape("line", { page: 1 }, "other page");
  expect(shapesOnPage([text, other, shape("ink")], 0).map((item) => item.__clientId)).toEqual(["ink"]);
});
