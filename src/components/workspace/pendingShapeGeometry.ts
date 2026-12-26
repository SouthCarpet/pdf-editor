// Plan 177 A4 part S: a new highlight, note, rectangle, ellipse, line or ink
// stroke, from the store to the screen. Pure functions over the viewport of
// pdf.js, which knows the turn of the page and the origin of its box. The layer
// (`PendingShapeLayer.tsx`) draws what these functions give, and
// `pendingShapeEdit.ts` moves and resizes a shape.
//
// The look is the look of the saved file on the page of this app: no
// appearance stream is in the file for these kinds, so pdf.js draws them from
// the dictionary. It draws each border solid and no line ends, and the file
// holds no corner radius and no smoothing.
import type { PageViewport } from "pdfjs-dist";
import type { Annotation, NoteIcon } from "@/bindings";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import { toScreenRect, type ScreenRect } from "./detectedFieldGeometry";
import { rgbToCss } from "./pendingAnnotationGeometry";

const SHAPE_TYPES = ["highlight", "note", "square", "circle", "line", "ink"] as const;

type ShapeType = (typeof SHAPE_TYPES)[number];
export type Shape<T extends ShapeType> = Extract<Annotation, { type: T }>;
export type ShapeAnnotation = { [T in ShapeType]: Shape<T> }[ShapeType];
export type PendingShape = ClientAnnotation & ShapeAnnotation;
/** The new coordinates of a shape after a drag, for `update` of the store. */
export type ShapePlace = Partial<ShapeAnnotation>;

export type PdfRect = [number, number, number, number];
export type Point = [number, number];
export type Coordinate = number | null;

/** The writer gives a note this rectangle, from its lower left corner. */
const NOTE_SIZE_PT = 20;

export function isShape<T extends Annotation>(annotation: T): annotation is T & ShapeAnnotation {
  return (SHAPE_TYPES as readonly string[]).includes(annotation.type);
}

export function shapesOnPage(annotations: readonly ClientAnnotation[], page: number): PendingShape[] {
  return annotations.filter(isShape).filter((shape) => shape.page === page);
}

/** The coordinates of a shape, each point changed by `change`. */
export function changePoints(
  shape: ShapeAnnotation,
  change: (x: Coordinate, y: Coordinate) => Point,
): ShapePlace {
  switch (shape.type) {
    case "highlight":
      return {
        quads: shape.quads.map(([x1, y1, x2, y2, x3, y3, x4, y4]) => [
          ...change(x1, y1),
          ...change(x2, y2),
          ...change(x3, y3),
          ...change(x4, y4),
        ]),
      };
    case "note": {
      const [x, y] = change(shape.x, shape.y);
      return { x, y };
    }
    case "square":
    case "circle": {
      const [x0, y0, x1, y1] = shape.rect;
      return { rect: [...change(x0, y0), ...change(x1, y1)] };
    }
    case "line":
      return { from: change(...shape.from), to: change(...shape.to) };
    case "ink":
      return { lines: shape.lines.map((line) => line.map(([x, y]) => change(x, y))) };
  }
}

export function pointsOf(shape: ShapeAnnotation): Point[] {
  const points: Point[] = [];
  changePoints(shape, (x, y) => {
    const point: Point = [x ?? Number.NaN, y ?? Number.NaN];
    points.push(point);
    return point;
  });
  return points;
}

export function boxAround(points: readonly Point[]): PdfRect | null {
  const box = points.reduce<PdfRect>(
    ([x0, y0, x1, y1], [x, y]) => [
      Math.min(x0, x),
      Math.min(y0, y),
      Math.max(x1, x),
      Math.max(y1, y),
    ],
    [Infinity, Infinity, -Infinity, -Infinity],
  );
  return box.every(Number.isFinite) ? box : null;
}

/** The box around the points of a shape in PDF points, without the pen.
 * `null` when a coordinate is missing, or when the shape has no point. */
export function shapeBox(shape: ShapeAnnotation): PdfRect | null {
  const box = boxAround(pointsOf(shape));
  if (box === null || shape.type !== "note") return box;
  return [box[0], box[1], box[0] + NOTE_SIZE_PT, box[1] + NOTE_SIZE_PT];
}

/** What to paint for one shape, in pixels of the page image. */
export interface ShapePaint {
  /** SVG path data. pdf.js paints the parts one after another. */
  paths: string[];
  stroke?: string;
  strokeWidth: number;
  fill?: string;
  opacity: number;
  /** The colour goes over the page like ink of a marker. */
  multiply?: boolean;
  /** The page shows only the part inside this box. */
  clip?: ScreenRect;
  note?: { icon: NoteIcon; box: ScreenRect };
}

/** pdf.js draws a border of 1 when the width in the file is more than half
 * of one side of the rectangle. */
function drawnWidth(width: Coordinate, [x0, y0, x1, y1]: PdfRect): number {
  const halfX = (x1 - x0) / 2;
  const halfY = (y1 - y0) / 2;
  const written = width ?? 0;
  const isTooWide = halfX > 0 && halfY > 0 && (written > halfX || written > halfY);
  return isTooWide ? 1 : written;
}

/** pdf.js draws no line thinner than one pixel. */
function penPx(widthPt: number, viewport: PageViewport): number {
  return Math.max(widthPt * viewport.scale, 1);
}

function opacityOf(value: Coordinate | undefined): number {
  return Math.min(Math.max(value ?? 1, 0), 1);
}

const px = (value: number) => Math.round(value * 100) / 100;

function linePath(points: readonly Point[], viewport: PageViewport): string {
  return points
    .map(([x, y], index) => {
      const [screenX, screenY] = viewport.convertToViewportPoint(x, y);
      return `${index === 0 ? "M" : "L"}${px(screenX)} ${px(screenY)}`;
    })
    .join("");
}

function rectPath([x0, y0, x1, y1]: PdfRect, viewport: PageViewport): string {
  return `${linePath([[x0, y0], [x1, y0], [x1, y1], [x0, y1]], viewport)}Z`;
}

function ellipsePath([x0, y0, x1, y1]: PdfRect, viewport: PageViewport): string {
  const { width, height } = toScreenRect([x0, y0, x1, y1], viewport)!;
  const [midX, midY] = [(x0 + x1) / 2, (y0 + y1) / 2];
  const sides: Point[] = [[x0, midY], [midX, y1], [x1, midY], [midX, y0]];
  const [start, ...rest] = [...sides, sides[0]].map((side) => linePath([side], viewport).slice(1));
  return `M${start}${rest.map((side) => `A${px(width / 2)} ${px(height / 2)} 0 0 1 ${side}`).join("")}Z`;
}

function boxPaint(
  shape: Shape<"square"> | Shape<"circle">,
  box: PdfRect,
  viewport: PageViewport,
): ShapePaint | null {
  const width = drawnWidth(shape.border_width, box);
  const fill = shape.fill_color;
  if (width === 0 && fill === null) return null;
  // The border is inside the rectangle.
  const half = width / 2;
  const inner: PdfRect = [box[0] + half, box[1] + half, box[2] - half, box[3] - half];
  return {
    paths: [shape.type === "square" ? rectPath(inner, viewport) : ellipsePath(inner, viewport)],
    stroke: rgbToCss(shape.border_color),
    strokeWidth: penPx(width, viewport),
    fill: fill ? rgbToCss(fill) : undefined,
    // The file has one opacity, for the fill and the border.
    opacity: opacityOf(fill?.[3]),
  };
}

function notePaint(shape: Shape<"note">, box: PdfRect, viewport: PageViewport): ShapePaint {
  return {
    paths: [rectPath([box[0] + 0.5, box[1] + 0.5, box[2] - 0.5, box[3] - 0.5], viewport)],
    stroke: "rgb(0, 0, 0)",
    strokeWidth: penPx(1, viewport),
    fill: rgbToCss(shape.color),
    opacity: 1,
    note: { icon: shape.icon, box: toScreenRect(box, viewport)! },
  };
}

/** The rectangle in the file is the box of the points, without the pen, and
 * pdf.js cuts the drawing there. So a straight stroke does not show. */
function inkPaint(shape: Shape<"ink">, box: PdfRect, viewport: PageViewport): ShapePaint | null {
  const strokes = (shape.lines as Point[][]).filter((line) => line.length > 1);
  if (strokes.length === 0 || box[0] === box[2] || box[1] === box[3]) return null;
  return {
    paths: strokes.map((line) => linePath(line, viewport)),
    stroke: rgbToCss(shape.color),
    strokeWidth: penPx(drawnWidth(shape.width, box) || 1, viewport),
    opacity: opacityOf(shape.opacity),
    clip: toScreenRect(box, viewport)!,
  };
}

/** `null` for a shape that the page would not show. */
export function shapePaint(shape: ShapeAnnotation, viewport: PageViewport): ShapePaint | null {
  const box = shapeBox(shape);
  if (box === null) return null;
  const points = pointsOf(shape);
  switch (shape.type) {
    case "highlight":
      return {
        // pdf.js paints the box around the four points of each quad.
        paths: shape.quads.map((_, index) =>
          rectPath(boxAround(points.slice(index * 4, index * 4 + 4))!, viewport),
        ),
        strokeWidth: 0,
        fill: rgbToCss(shape.color),
        opacity: opacityOf(shape.opacity),
        multiply: true,
      };
    case "note":
      return notePaint(shape, box, viewport);
    case "square":
    case "circle":
      return boxPaint(shape, box, viewport);
    case "line":
      return {
        paths: [linePath(points, viewport)],
        stroke: rgbToCss(shape.color),
        strokeWidth: penPx(drawnWidth(shape.width, box) || 1, viewport),
        opacity: 1,
      };
    case "ink":
      return inkPaint(shape, box, viewport);
  }
}
