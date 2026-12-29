// Plan 177 A4 part W: how a new shape looks on the page. The places come from
// the table that the writer of the file is tested with too
// (`src-tauri/tests/shape_look_test.rs`), so the page and the file cannot
// differ. `pendingShapes.disk.test.ts` compares both on a real file.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { BorderStyle } from "@/bindings";
import { pageViewport } from "@/test/pageViewport";
import { shape } from "@/test/shapeFixtures";
import type { PdfRect, Point, ShapeAnnotation } from "../pendingShapeGeometry";
import { shapeLook, shapePaint, type Part } from "../pendingShapePaint";

interface Case {
  name: string;
  item: ShapeAnnotation;
  box: PdfRect;
  /** The ends of the segments, and the pen (0: a fill). */
  parts: { points: Point[]; pen: number }[];
}
const CASES = JSON.parse(readFileSync("src-tauri/tests/fixtures/shape-cases.json", "utf8")) as Case[];

const round = (value: number) => Math.round(value * 100) / 100 || 0;
const roundPoint = ([x, y]: Point) => [round(x), round(y)];
const placeOf = ({ path, pen }: Part) => ({
  points: path.flatMap(([, ...points]) => points.slice(-1)).map(roundPoint),
  pen: pen?.width ?? 0,
});

describe("the table of the file and of the page", () => {
  it.each(CASES.map((item) => [item.name, item] as const))("%s", (_name, { item, box, parts }) => {
    const look = shapeLook(item)!;
    expect(look.box.map(round)).toEqual(box.map(round));
    expect(look.parts.map(placeOf)).toEqual(
      parts.map(({ points, pen }) => ({ points: points.map(roundPoint), pen })),
    );
  });
});

// The page box [100, 150, 500, 700] turned by 90 degrees puts a point (x, y)
// at (y - 150, x - 100) on the screen.
const TURNED = pageViewport({ viewBox: [100, 150, 500, 700], turn: 90 });
const paths = (item: ShapeAnnotation, viewport = TURNED) => shapePaint(item, viewport)?.map(({ path }) => path);

describe("the place on the screen", () => {
  it("draws all quads of a highlight as one path, on a turned page", () => {
    expect(paths(shape("highlight"))).toEqual([
      "M150 100L150 220L190 220L190 100ZM110 100L110 160L130 160L130 100Z",
    ]);
  });

  it("draws the border of a rectangle on its rectangle, half inside and half outside", () => {
    expect(shapePaint(shape("square"), TURNED)).toMatchObject([
      { path: "M150 100L150 220L190 220L190 100Z", strokeWidth: 4 },
    ]);
  });

  it("draws the strokes of an ink drawing as one path, on a turned page", () => {
    expect(paths(shape("ink"))).toEqual(["M150 100L190 160L160 220M170 110L180 130"]);
  });

  // The page box is 400 x 550 pt. From (200, 300) to (320, 340) is 100 to 220 pt
  // from its left side and 150 to 190 pt from its lower side.
  it.each([
    [0, "M100 400L220 360"],
    [90, "M150 100L190 220"],
    [180, "M300 150L180 190"],
    [270, "M400 300L360 180"],
  ] as const)("places a line on a page turned by %d degrees with an offset page box", (turn, path) => {
    const viewport = pageViewport({ viewBox: [100, 150, 500, 700], turn });
    expect(paths(shape("line", { arrow_end: "none" }), viewport)).toEqual([path]);
  });
});

describe("the look", () => {
  it("scales the pen and the dash with the zoom, and draws at least one pixel", () => {
    const at = (scale: number) =>
      shapePaint(shape("line", { style: "dashed" }), pageViewport({ scale }))!.map(({ strokeWidth, dash }) => [strokeWidth, dash]);
    // The arrow has no dash.
    expect(at(4)).toEqual([[12, [12, 12]], [12, undefined]]);
    expect(at(0.25)).toEqual([[1, [0.75, 0.75]], [1, undefined]]);
  });

  it.each([
    ["solid", undefined],
    ["dashed", [3, 3]],
  ] as [BorderStyle, number[] | undefined][])("a %s border has the dash of the file", (style, dash) => {
    const items = [shape("square", { border_style: style }), shape("line", { style, arrow_end: "none" })];
    const upright = pageViewport();
    expect(items.map((item) => shapePaint(item, upright)![0].dash)).toEqual([dash, dash]);
  });

  // Oracle: plan 177 A6, call 21, "round dots of a thick dotted border". A dot
  // has the width of the pen, and the space of one dot is beside it.
  it.each([
    [1, 320, 2],
    [3, 53, 6.0377],
    [8, 20, 16],
  ])("a dotted border of %d has %d round dots around 320 pt", (border_width, count, step) => {
    const [part] = shapePaint(shape("square", { border_style: "dotted", border_width }), pageViewport({ scale: 1 }))!;
    // A dash with no length and round ends is a dot.
    expect(part).toMatchObject({ round: true, strokeWidth: border_width, dash: [0, expect.closeTo(step, 3)] });
    expect(part.dash![1] * count).toBeCloseTo(320, 6);
  });

  it("the dots of a line fill its length, and a line shorter than two dots has one", () => {
    const dots = (to: [number, number]) =>
      shapePaint(shape("line", { style: "dotted", width: 3, arrow_end: "none", to }), pageViewport({ scale: 1 }))![0].dash;
    // From (200, 300): 100 pt with a pen of 3 is 17 steps.
    expect(dots([300, 300])).toEqual([0, expect.closeTo(100 / 17, 6)]);
    expect(dots([204, 300])).toEqual([0, 6]);
  });

  it("keeps the border opaque when the fill is clear", () => {
    expect(shapePaint(shape("circle"), TURNED)).toMatchObject([
      { fill: "rgb(0, 255, 0)", opacity: 0.4 },
      { stroke: "rgb(0, 0, 255)", opacity: 1, strokeWidth: 4 },
    ]);
  });

  it("colours the page under a highlight, not over it", () => {
    expect(shapePaint(shape("highlight"), TURNED)).toMatchObject([
      { fill: "rgb(255, 204, 0)", opacity: 0.5, multiply: true },
    ]);
  });

  it("draws an ink stroke with round ends and its opacity", () => {
    expect(shapePaint(shape("ink"), TURNED)).toMatchObject([{ round: true, opacity: 0.5, strokeWidth: 5 }]);
  });

  it("gives a note its own colour, a black outline and the icon that the user chose", () => {
    const comment = shapePaint(shape("note"), TURNED)!;
    expect(comment.map(({ fill, stroke }) => fill ?? stroke)).toEqual(["rgb(255, 204, 51)", "rgb(0, 0, 0)", "rgb(0, 0, 0)"]);
    const icons = (["comment", "check", "cross", "key", "note", "insert"] as const).map(
      (icon) => shapePaint(shape("note", { icon }), TURNED)![0].path,
    );
    expect(new Set(icons).size).toBe(6);
  });

  it("draws no rectangle without a border and a fill", () => {
    expect(shapePaint(shape("square", { border_width: 0 }), TURNED)).toBeNull();
  });
});

describe("damaged input", () => {
  it.each([
    ["a highlight with no quads", shape("highlight", { quads: [] })],
    ["a highlight with a missing coordinate", shape("highlight", { quads: [[1, 2, 3, 4, 5, 6, 7, null]] })],
    ["a highlight with no height", shape("highlight", { quads: [[1, 2, 30, 2, 1, 2, 30, 2]] })],
    ["a note with a missing coordinate", shape("note", { y: null })],
    ["a rectangle with a missing coordinate", shape("square", { rect: [1, null, 3, 4] })],
    ["an ellipse with a missing coordinate", shape("circle", { rect: [null, 2, 3, 4] })],
    ["a line with a missing coordinate", shape("line", { to: [null, 2] })],
    ["a line with no length and no ends", shape("line", { to: [200, 300], arrow_end: "none" })],
    ["an ink drawing with no lines", shape("ink", { lines: [] })],
    ["an ink drawing with an empty line", shape("ink", { lines: [[]] })],
    ["an ink drawing with one point", shape("ink", { lines: [[[200, 300]]] })],
    ["an ink stroke that stays on one point", shape("ink", { lines: [[[200, 300], [200, 300]]] })],
    ["an ink drawing with a missing coordinate", shape("ink", { lines: [[[1, 2], [null, 4]]] })],
  ])("draws nothing for %s", (_name, damaged) => {
    expect(shapePaint(damaged, TURNED)).toBeNull();
  });
});
