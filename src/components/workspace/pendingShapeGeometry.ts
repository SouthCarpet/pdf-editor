// Plan 177 A4 part S: where a new highlight, note, rectangle, ellipse, line or
// ink stroke is, in PDF points. Pure functions. `pendingShapePaint.ts` has the
// look of a shape, and `pendingShapeEdit.ts` moves and resizes it.
import type { Annotation } from "@/bindings";
import type { ClientAnnotation } from "@/stores/annotationsStore";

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
