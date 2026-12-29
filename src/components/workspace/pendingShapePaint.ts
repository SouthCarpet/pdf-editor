// Plan 177 A4 part W: how a new shape looks. `shapeLook` gives its paint in
// PDF points, `shapePaint` puts that on the screen for `PendingShapeLayer.tsx`.
//
// `src-tauri/src/services/shape_look.rs` has the same rules for the saved file.
// `src-tauri/tests/fixtures/shape-cases.json` is the table that both must
// match, and both read the icons from `src/lib/noteIcons.json`. The file holds
// no corner radius and no smoothing, so the layer draws neither.
import type { PageViewport } from "pdfjs-dist";
import type { BorderStyle, LineEnd } from "@/bindings";
import noteIcons from "@/lib/noteIcons.json";
import { rgbToCss } from "./pendingAnnotationGeometry";
import {
  boxAround,
  pointsOf,
  shapeBox,
  type Coordinate,
  type PdfRect,
  type Point,
  type Shape,
  type ShapeAnnotation,
} from "./pendingShapeGeometry";

type Rgb = [number | null, number | null, number | null];

/** `M` and `L` have one point, `C` has three, `Z` has none. */
export type Segment = [step: "M" | "L" | "C" | "Z", ...points: Point[]];

interface Pen {
  width: number;
  /** On and off, in points. Empty for a solid line. */
  dash: readonly number[];
  round: boolean;
}

/** One paint step: a fill, or a stroke when there is a pen. */
export interface Part {
  path: Segment[];
  color: Rgb;
  pen?: Pen;
  opacity: number;
  /** The colour goes over the page like ink of a marker. */
  multiply?: boolean;
}

export interface ShapeLook {
  /** All the paint, half of the pen included. */
  box: PdfRect;
  parts: Part[];
}

const NOTE_OUTLINE_PT = 1;
const BLACK: Rgb = [0, 0, 0];
/** The arms of an arrow leave the line at 30 degrees. */
const ARROW_COS = Math.cos(Math.PI / 6);
/** From the middle of a quarter circle to its Bézier handles, for radius 1. */
const CIRCLE_HANDLE = 0.5522848;

const solidPen = (width: number): Pen => ({ width, dash: [], round: false });

/** The pen of a border or a line with `length` points around it. */
function penOf(style: BorderStyle, width: number, length: number): Pen {
  switch (style) {
    case "solid":
      return solidPen(width);
    case "dashed":
      return { width, dash: [3, 3], round: false };
    case "dotted":
      return { width, dash: [0, dotStep(width, length)], round: true };
  }
}

/** A dot is a dash with no length and round ends, so it is as big as the pen.
 * Between two dots is the space of about one dot: the dots come out even, and
 * the last one is not on the first one. */
function dotStep(width: number, length: number): number {
  const step = 2 * width;
  return length >= step ? length / Math.round(length / step) : step;
}

/** The way around an ellipse, by the second formula of Ramanujan. */
function aroundEllipse([x0, y0, x1, y1]: PdfRect): number {
  const [rx, ry] = [(x1 - x0) / 2, (y1 - y0) / 2];
  const sum = rx + ry;
  if (sum <= 0) return 0;
  const flat = 3 * ((rx - ry) / sum) ** 2;
  return Math.PI * sum * (1 + flat / (10 + Math.sqrt(4 - flat)));
}

function opacityOf(value: Coordinate | undefined): number {
  return Math.min(Math.max(value ?? 1, 0), 1);
}

function grow([x0, y0, x1, y1]: PdfRect, by: number): PdfRect {
  return [x0 - by, y0 - by, x1 + by, y1 + by];
}

/** The box around some boxes. */
function join(boxes: readonly PdfRect[]): PdfRect | null {
  return boxAround(boxes.flatMap(([x0, y0, x1, y1]): Point[] => [[x0, y0], [x1, y1]]));
}

const corners = ([x0, y0, x1, y1]: PdfRect): Point[] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];

function openPath(points: readonly Point[]): Segment[] {
  return points.map((point, index) => [index === 0 ? "M" : "L", point]);
}

const polygon = (points: readonly Point[]): Segment[] => [...openPath(points), ["Z"]];

function ellipse([x0, y0, x1, y1]: PdfRect): Segment[] {
  const [rx, ry] = [(x1 - x0) / 2, (y1 - y0) / 2];
  const [mx, my] = [x0 + rx, y0 + ry];
  const [hx, hy] = [rx * CIRCLE_HANDLE, ry * CIRCLE_HANDLE];
  return [
    ["M", [x1, my]],
    ["C", [x1, my + hy], [mx + hx, y1], [mx, y1]],
    ["C", [mx - hx, y1], [x0, my + hy], [x0, my]],
    ["C", [x0, my - hy], [mx - hx, y0], [mx, y0]],
    ["C", [mx + hx, y0], [x1, my - hy], [x1, my]],
    ["Z"],
  ];
}

const stroke = (path: Segment[], color: Rgb, pen: Pen): Part => ({ path, color, pen, opacity: 1 });

/** A line of width 0 is still a line, so it gets a pen of 1. */
const linePen = (width: Coordinate) => (width !== null && width > 0 ? width : 1);

/** One path for all quads, so the colour is not darker where two overlap. */
function highlightLook(shape: Shape<"highlight">, box: PdfRect): ShapeLook {
  const points = pointsOf(shape);
  const quads = shape.quads.map((_, index) => boxAround(points.slice(index * 4, index * 4 + 4))!);
  const path = quads.flatMap((quad) => polygon(corners(quad)));
  return { box, parts: [{ path, color: shape.color, opacity: opacityOf(shape.opacity), multiply: true }] };
}

/** The fill and the border are two steps: the fill can be transparent, the
 * border is not. The middle of the border is on the rectangle of the user. */
function borderedLook(shape: Shape<"square"> | Shape<"circle">, box: PdfRect): ShapeLook {
  const [x0, y0, x1, y1] = box;
  const [path, around] =
    shape.type === "circle"
      ? [ellipse(box), aroundEllipse(box)]
      : [polygon(corners(box)), 2 * (x1 - x0 + y1 - y0)];
  const width = Math.max(shape.border_width ?? 0, 0);
  const parts: Part[] = [];
  if (shape.fill_color) {
    const [red, green, blue, opacity] = shape.fill_color;
    parts.push({ path, color: [red, green, blue], opacity: opacityOf(opacity) });
  }
  if (width > 0) parts.push(stroke(path, shape.border_color, penOf(shape.border_style, width, around)));
  return { box: grow(box, width / 2), parts };
}

interface EndLook {
  /** Filled, or a stroke when the path is open. */
  head?: { path: Segment[]; isOpen?: boolean };
  /** How far from its end the line stops, so that it does not come out of the
   * tip of an arrow. */
  covers: number;
}

/** The end of a line at `tip`. `along` points out of the line, with length 1. */
function lineEnd(end: LineEnd, tip: Point, along: Point, pen: number): EndLook {
  const arm = Math.max(4 * pen, 6);
  const half = Math.max(2 * pen, 3);
  const back = arm * ARROW_COS;
  // `forward` points along the line and `left` to its left side.
  const at = (forward: number, left: number): Point => [
    tip[0] + along[0] * forward - along[1] * left,
    tip[1] + along[1] * forward + along[0] * left,
  ];
  switch (end) {
    case "none":
      return { covers: 0 };
    case "open_arrow": {
      // The tip of a pen that turns at this angle is one pen further on.
      const arms = [at(-pen - back, arm / 2), at(-pen, 0), at(-pen - back, -arm / 2)];
      return { head: { path: openPath(arms), isOpen: true }, covers: pen };
    }
    case "closed_arrow":
      return {
        head: { path: polygon([tip, at(-back, arm / 2), at(-back, -arm / 2)]) },
        covers: back / 2,
      };
    case "diamond":
      return { head: { path: polygon([at(half, 0), at(0, half), at(-half, 0), at(0, -half)]) }, covers: 0 };
    case "square": {
      const sides = [at(half, half), at(-half, half), at(-half, -half), at(half, -half)];
      return { head: { path: polygon(sides) }, covers: 0 };
    }
    case "circle":
      return { head: { path: ellipse([tip[0] - half, tip[1] - half, tip[0] + half, tip[1] + half]) }, covers: 0 };
  }
}

function endsOf(path: readonly Segment[]): Point[] {
  return path.flatMap(([, ...points]) => points.slice(-1));
}

function lineLook(shape: Shape<"line">, box: PdfRect): ShapeLook {
  const pen = linePen(shape.width);
  const [from, to] = pointsOf(shape);
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const length = Math.hypot(dx, dy);
  // A line with no length points to the right.
  const along: Point = length > 0 ? [dx / length, dy / length] : [1, 0];
  const start = lineEnd(shape.arrow_start, from, [-along[0], -along[1]], pen);
  const end = lineEnd(shape.arrow_end, to, along, pen);

  const parts: Part[] = [];
  const last = length - end.covers;
  if (last > start.covers) {
    const at = (distance: number): Point => [from[0] + along[0] * distance, from[1] + along[1] * distance];
    const line = penOf(shape.style, pen, last - start.covers);
    parts.push(stroke(openPath([at(start.covers), at(last)]), shape.color, line));
  }
  const boxes = [grow(box, pen / 2)];
  for (const { head } of [start, end]) {
    if (head === undefined) continue;
    const { path, isOpen } = head;
    boxes.push(grow(boxAround(endsOf(path))!, isOpen ? pen / 2 : 0));
    parts.push(isOpen ? stroke(path, shape.color, solidPen(pen)) : { path, color: shape.color, opacity: 1 });
  }
  return { box: join(boxes)!, parts };
}

/** One path for all strokes, so the colour is not darker where two cross. A
 * stroke that stays on one point shows nothing. */
function inkLook(shape: Shape<"ink">): ShapeLook | null {
  const width = linePen(shape.width);
  const strokes = (shape.lines as Point[][]).filter(
    (line) => line.some(([x, y]) => x !== line[0][0] || y !== line[0][1]),
  );
  const box = boxAround(strokes.flat());
  if (box === null) return null;
  return {
    box: grow(box, width / 2),
    parts: [{
      path: strokes.flatMap(openPath),
      color: shape.color,
      pen: { width, dash: [], round: true },
      opacity: opacityOf(shape.opacity),
    }],
  };
}

/** `M 1 2 L 3 4 C 1 2 3 4 5 6 Z`, moved by `x`, `y`. */
function iconPath(text: string, [x, y]: Point): Segment[] {
  return [...text.matchAll(/([MLCZ])([^MLCZ]*)/g)].map(([, step, numbers]) => {
    const points = [...numbers.matchAll(/(\S+) (\S+)/g)];
    return [step, ...points.map(([, dx, dy]): Point => [x + Number(dx), y + Number(dy)])] as Segment;
  });
}

function noteLook(shape: Shape<"note">, box: PdfRect): ShapeLook {
  const icon = noteIcons[shape.icon];
  const corner: Point = [box[0], box[1]];
  const outline = (text: string): Part => ({
    path: iconPath(text, corner),
    color: BLACK,
    pen: { width: NOTE_OUTLINE_PT, dash: [], round: true },
    opacity: 1,
  });
  const body: Part = { path: iconPath(icon.shape, corner), color: shape.color, opacity: 1 };
  return { box, parts: [body, outline(icon.shape), ...(icon.lines === "" ? [] : [outline(icon.lines)])] };
}

function lookIn(shape: ShapeAnnotation, box: PdfRect): ShapeLook | null {
  switch (shape.type) {
    case "highlight":
      return highlightLook(shape, box);
    case "note":
      return noteLook(shape, box);
    case "square":
    case "circle":
      return borderedLook(shape, box);
    case "line":
      return lineLook(shape, box);
    case "ink":
      return inkLook(shape);
  }
}

/** `null` for a shape that paints nothing. The file does not get it. */
export function shapeLook(shape: ShapeAnnotation): ShapeLook | null {
  const box = shapeBox(shape);
  const look = box && lookIn(shape, box);
  if (!look || look.parts.length === 0) return null;
  const [x0, y0, x1, y1] = look.box;
  return x1 > x0 && y1 > y0 ? look : null;
}

/** One paint step on the screen: a fill or a stroke. */
export interface ScreenPart {
  /** SVG path data, in pixels of the page image. */
  path: string;
  fill?: string;
  stroke?: string;
  strokeWidth: number;
  dash?: number[];
  round: boolean;
  opacity: number;
  multiply: boolean;
}

const px = (value: number) => Math.round(value * 100) / 100;

function screenPath(path: readonly Segment[], viewport: PageViewport): string {
  return path
    .map(([step, ...points]) =>
      step + points.map(([x, y]) => viewport.convertToViewportPoint(x, y).map(px).join(" ")).join(" "),
    )
    .join("");
}

function screenPart({ path, color, pen, opacity, multiply = false }: Part, viewport: PageViewport): ScreenPart {
  const css = rgbToCss(color);
  return {
    path: screenPath(path, viewport),
    ...(pen ? { stroke: css } : { fill: css }),
    // pdf.js draws no line thinner than one pixel.
    strokeWidth: pen ? Math.max(pen.width * viewport.scale, 1) : 0,
    dash: pen && pen.dash.length > 0 ? pen.dash.map((length) => length * viewport.scale) : undefined,
    round: pen?.round ?? false,
    opacity,
    multiply,
  };
}

/** What the page shows of a shape, from the back to the front. */
export function shapePaint(shape: ShapeAnnotation, viewport: PageViewport): ScreenPart[] | null {
  return shapeLook(shape)?.parts.map((part) => screenPart(part, viewport)) ?? null;
}
