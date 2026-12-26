// Plan 177 A4 part S, controller calls 15 and 16: a drag moves or resizes a new
// shape. Oracle: the plan (a shape stays on the page box, never turns inside
// out, a drag that changes nothing gives nothing, a target of at least 12 px)
// and plain arithmetic on a page box that starts at 100, 150.
import { describe, expect, it } from "vitest";
import { pageViewport } from "@/test/pageViewport";
import { SHAPE_KINDS, shape } from "@/test/shapeFixtures";
import { dragHandle, moveShape, selectionBox, shapeHandles, shapeTarget } from "../pendingShapeEdit";
import { shapeBox, type PendingShape, type ShapePlace } from "../pendingShapeGeometry";

const VIEW_BOX = [100, 150, 500, 700];
const TURNS = [0, 90, 180, 270] as const;
const view = (turn: (typeof TURNS)[number] = 0, scale = 1) => pageViewport({ viewBox: VIEW_BOX, turn, scale });

const applied = (item: PendingShape, place: ShapePlace | null) => ({ ...item, ...place }) as PendingShape;
const boxAfter = (item: PendingShape, place: ShapePlace | null) =>
  shapeBox(applied(item, place))!.map((value) => Math.round(value * 100) / 100);

/** 20 pixels right and 10 down, in points on the page of each turn. */
const MOVED_BY = { 0: [20, -10], 90: [10, 20], 180: [-20, 10], 270: [-10, -20] } as const;

describe("a move", () => {
  it.each(TURNS.flatMap((turn) => SHAPE_KINDS.map((kind) => [kind, turn] as const)))(
    "moves a %s by the distance of the pointer on a page turned by %d",
    (kind, turn) => {
      const item = shape(kind) as PendingShape;
      const [x0, y0, x1, y1] = shapeBox(item)!;
      const [dx, dy] = MOVED_BY[turn];
      expect(boxAfter(item, moveShape(item, view(turn), 20, 10))).toEqual([x0 + dx, y0 + dy, x1 + dx, y1 + dy]);
    },
  );

  it("moves half as far on the page at 200 %", () => {
    const item = shape("square");
    expect(moveShape(item, view(0, 2), 20, 0)).toEqual({ rect: [210, 300, 330, 340] });
  });

  it.each(SHAPE_KINDS)("keeps a %s on the page box and keeps its size", (kind) => {
    const item = shape(kind) as PendingShape;
    const [x0, y0, x1, y1] = shapeBox(item)!;
    // Far to the left and down: the corner of the box is at 100, 150.
    expect(boxAfter(item, moveShape(item, view(), -5000, 5000))).toEqual([100, 150, 100 + x1 - x0, 150 + y1 - y0]);
    expect(boxAfter(item, moveShape(item, view(), 5000, -5000))).toEqual([500 - (x1 - x0), 700 - (y1 - y0), 500, 700]);
  });

  it("moves every quad of a highlight and every stroke of an ink drawing", () => {
    expect(moveShape(shape("highlight"), view(), 10, 0)).toEqual({
      quads: [
        [210, 340, 330, 340, 210, 300, 330, 300],
        [210, 280, 270, 280, 210, 260, 270, 260],
      ],
    });
    expect(moveShape(shape("ink"), view(), 0, -10)).toEqual({
      lines: [
        [[200, 310], [260, 350], [320, 320]],
        [[210, 330], [230, 340]],
      ],
    });
  });

  it("moves both ends of a line", () => {
    expect(moveShape(shape("line"), view(), 10, 0)).toEqual({ from: [210, 300], to: [330, 340] });
  });

  it.each(SHAPE_KINDS)("gives nothing for a %s that ends where it began", (kind) => {
    expect(moveShape(shape(kind), view(), 0, 0)).toBeNull();
  });

  it("gives nothing when the page edge already stops the shape", () => {
    const item = shape("square", { rect: [100, 300, 220, 340] });
    expect(moveShape(item, view(), -30, 0)).toBeNull();
  });

  it("gives nothing for a shape that is wider than the page and does not move", () => {
    const item = shape("square", { rect: [50, 300, 900, 340] });
    expect(moveShape(item, view(), 0, 0)).toBeNull();
    expect(dragHandle(item, view(), "left", 0, 0)).toBeNull();
  });

  it("makes a shape that is wider than the page fit", () => {
    const item = shape("square", { rect: [50, 300, 900, 340] });
    expect(moveShape(item, view(), 5, 0)).toEqual({ rect: [100, 300, 500, 340] });
  });

  it("moves a straight ink stroke, which has no height", () => {
    const item = shape("ink", { lines: [[[200, 300], [320, 300]]] });
    expect(moveShape(item, view(), 10, -20)).toEqual({ lines: [[[210, 320], [330, 320]]] });
  });
});

describe("a resize", () => {
  it.each([
    ["left", -20, [180, 300, 320, 340]],
    ["right", 30, [200, 300, 350, 340]],
    ["top", -10, [200, 300, 320, 350]],
    ["bottom", 15, [200, 285, 320, 340]],
  ] as const)("moves only the %s side", (name, distance, rect) => {
    const across = name === "left" || name === "right";
    const place = dragHandle(shape("circle"), view(), name, across ? distance : 7, across ? 7 : distance);
    expect(place).toEqual({ rect });
  });

  it("moves the side that the user sees on a page turned by 90 degrees", () => {
    // The right side of the screen is the upper side of the page.
    expect(dragHandle(shape("square"), view(90), "right", 25, 0)).toEqual({ rect: [200, 300, 320, 365] });
  });

  it.each(["left", "right", "top", "bottom"] as const)("stops at 12 points when %s passes the other side", (name) => {
    const distance = name === "left" || name === "top" ? 5000 : -5000;
    const [x0, y0, x1, y1] = boxAfter(shape("square"), dragHandle(shape("square"), view(), name, distance, distance));
    const across = name === "left" || name === "right";
    expect([x1 - x0, y1 - y0]).toEqual(across ? [12, 40] : [120, 12]);
  });

  it("stops at the page edge", () => {
    expect(dragHandle(shape("square"), view(), "right", 5000, 0)).toEqual({ rect: [200, 300, 500, 340] });
  });

  it("scales every point of a highlight and of an ink drawing, not the pen", () => {
    // From 120 points wide to 240: each distance from the left side doubles.
    expect(dragHandle(shape("highlight"), view(), "right", 120, 0)).toEqual({
      quads: [
        [200, 340, 440, 340, 200, 300, 440, 300],
        [200, 280, 320, 280, 200, 260, 320, 260],
      ],
    });
    expect(dragHandle(shape("ink"), view(), "right", 120, 0)).toEqual({
      lines: [
        [[200, 300], [320, 340], [440, 310]],
        [[220, 320], [260, 330]],
      ],
    });
  });

  it("resizes a straight ink stroke with no division by zero", () => {
    const item = shape("ink", { lines: [[[200, 300], [320, 300]]] });
    expect(shapeHandles(item, view()).map(({ id }) => id)).toEqual(["left", "right"]);
    expect(dragHandle(item, view(), "right", 60, 0)).toEqual({ lines: [[[200, 300], [380, 300]]] });
  });

  it("moves one end of a line and leaves the other", () => {
    expect(dragHandle(shape("line"), view(), "to", 10, 20)).toEqual({ to: [330, 320] });
    expect(dragHandle(shape("line"), view(), "from", 5000, 5000)).toEqual({ from: [500, 150] });
  });

  it.each(["left", "from"] as const)("gives nothing when the handle %s ends where it began", (name) => {
    expect(dragHandle(shape(name === "from" ? "line" : "square"), view(), name, 0, 0)).toBeNull();
  });
});

describe("the handles", () => {
  it("are one at each end of a line, none on a note and four on the others", () => {
    const names = (kind: (typeof SHAPE_KINDS)[number]) => shapeHandles(shape(kind), view()).map(({ id }) => id);
    expect(names("line")).toEqual(["from", "to"]);
    expect(names("note")).toEqual([]);
    for (const kind of ["square", "circle", "highlight", "ink"] as const) {
      expect(names(kind)).toEqual(["left", "right", "top", "bottom"]);
    }
  });

  it("lie on the sides of the shape on the screen", () => {
    // The page is 400 x 550; x 200..320 is 100..220, y 300..340 is 360..400.
    expect(shapeHandles(shape("square"), view())).toEqual([
      { id: "left", x: 100, y: 380 },
      { id: "right", x: 220, y: 380 },
      { id: "top", x: 160, y: 360 },
      { id: "bottom", x: 160, y: 400 },
    ]);
  });
});

describe("the target", () => {
  it.each([0.25, 1, 4])("of a thin line is at least 12 px wide at zoom %d", (scale) => {
    const target = shapeTarget(shape("line", { width: 1 }), view(0, scale));
    expect(target.length).toBeGreaterThan(0);
    for (const { filled, penPx } of target) expect(filled || penPx >= 12).toBe(true);
  });

  it("of an unfilled rectangle leaves its middle free, and of a filled one does not", () => {
    const filledParts = (item: PendingShape) => shapeTarget(item, view()).map(({ filled }) => filled);
    expect(filledParts(shape("square"))).toEqual([false]);
    expect(filledParts(shape("square", { fill_color: [1, 1, 1, 1] }))).toEqual([true, false]);
  });

  it("of a note is its whole square, also beside the icon", () => {
    // The square of 20 pt from (200, 300) is 100 to 120 px from the left.
    expect(shapeTarget(shape("note", { icon: "check" }), view())).toEqual([
      { path: "M100 380h20v20h-20Z", filled: true, penPx: 0 },
    ]);
  });

  it("of a thin highlight is 12 px high", () => {
    const item = shape("highlight", { quads: [[200, 302, 320, 302, 200, 300, 320, 300]] });
    // The middle of the highlight is at y 399 on the screen.
    expect(shapeTarget(item, view())).toEqual([{ path: "M100 393h120v12h-120Z", filled: true, penPx: 0 }]);
  });

  it("of a line with no length is a square of 12 px", () => {
    const item = shape("line", { to: [200, 300] });
    expect(shapeTarget(item, view())).toEqual([{ path: "M94 394h12v12h-12Z", filled: true, penPx: 0 }]);
  });

  it("is missing for a shape that shows nothing", () => {
    expect(shapeTarget(shape("square", { border_width: 0 }), view())).toEqual([]);
  });
});

it.each([
  ["a rectangle with a missing coordinate", shape("square", { rect: [200, null, 320, 340] })],
  ["a note with no place", shape("note", { x: null })],
  ["a line with a missing end", shape("line", { to: [null, null] })],
  ["a highlight with no quads", shape("highlight", { quads: [] })],
  ["an ink drawing with no lines", shape("ink", { lines: [] })],
] as [string, PendingShape][])("%s cannot be selected, moved or resized", (_name, item) => {
  expect(shapeTarget(item, view())).toEqual([]);
  expect(selectionBox(item, view())).toBeNull();
  expect(shapeHandles(item, view())).toEqual([]);
  expect(moveShape(item, view(), 10, 10)).toBeNull();
  expect(dragHandle(item, view(), "right", 10, 10)).toBeNull();
});

it("an ink drawing with one point shows nothing and throws nothing", () => {
  const item = shape("ink", { lines: [[[200, 300]]] });
  expect(shapeTarget(item, view())).toEqual([]);
  expect(shapeHandles(item, view())).toEqual([]);
});
