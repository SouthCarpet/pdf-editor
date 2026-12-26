// Plan 177 A4 part S: moves and resizes a new shape on the page. Each function
// takes a drag in pixels and gives the new coordinates for the store, or `null`
// when the shape stays as it is, so such a drag makes no step of Undo. A shape
// never leaves the page box (`viewport.viewBox`) and never turns inside out.
import type { PageViewport } from "pdfjs-dist";
import { toScreenRect, type ScreenRect } from "./detectedFieldGeometry";
import {
  MIN_RESIZE_SIZE_PT,
  clampRectToPage,
  keepRectOnPage,
  resizeScreenEdge,
  toPdfRect,
  type ResizeEdge,
} from "./pendingAnnotationGeometry";
import {
  boxAround,
  changePoints,
  pointsOf,
  shapeBox,
  type PdfRect,
  type Point,
  type Shape,
  type ShapeAnnotation,
  type ShapePlace,
} from "./pendingShapeGeometry";
import { shapePaint } from "./pendingShapePaint";

/** The smallest target of a thin shape on the screen. */
export const MIN_TARGET_PX = 12;
/** A smaller move is noise of the conversion between points and pixels. */
const SAME_PLACE_PT = 0.01;

/** One axis from the side `[from0, from1]` to `[to0, to1]`. A side without a
 * length (a straight ink stroke) has nothing to scale: its value only stays
 * inside the target. */
function axisChange(from0: number, from1: number, to0: number, to1: number) {
  if (from1 === from0) return (value: number) => Math.min(Math.max(value, to0), to1);
  const scale = (to1 - to0) / (from1 - from0);
  return (value: number) => to0 + (value - from0) * scale;
}

/** Fits the points of a shape from its box into the box `to`. */
function fitInto(shape: ShapeAnnotation, from: PdfRect, to: PdfRect): ShapePlace | null {
  if (from.every((value, side) => Math.abs(value - to[side]) < SAME_PLACE_PT)) return null;
  const changeX = axisChange(from[0], from[2], to[0], to[2]);
  const changeY = axisChange(from[1], from[3], to[1], to[3]);
  return changePoints(shape, (x, y) => [changeX(x ?? Number.NaN), changeY(y ?? Number.NaN)]);
}

/** The PDF point that is `dx`, `dy` pixels from `point` on the screen. */
function shiftPoint([x, y]: Point, viewport: PageViewport, dx: number, dy: number): Point {
  const [startX, startY] = viewport.convertToPdfPoint(0, 0);
  const [endX, endY] = viewport.convertToPdfPoint(dx, dy);
  return [x + endX - startX, y + endY - startY];
}

/** The shape moved by `dx`, `dy` pixels and kept on the page. `null` when it
 * stays where it is. */
export function moveShape(
  shape: ShapeAnnotation,
  viewport: PageViewport,
  dx: number,
  dy: number,
): ShapePlace | null {
  const box = shapeBox(shape);
  if (box === null || (dx === 0 && dy === 0)) return null;
  const [x0, y0] = shiftPoint([box[0], box[1]], viewport, dx, dy);
  const moved: PdfRect = [x0, y0, x0 + box[2] - box[0], y0 + box[3] - box[1]];
  return fitInto(shape, box, keepRectOnPage(moved, viewport.viewBox));
}

function resizeShape(
  shape: ShapeAnnotation,
  viewport: PageViewport,
  edge: ResizeEdge,
  delta: number,
): ShapePlace | null {
  const box = shapeBox(shape);
  if (box === null || delta === 0) return null;
  const screen = toScreenRect(keepRectOnPage(box, viewport.viewBox), viewport);
  if (screen === null) return null;
  const at = {
    left: screen.x,
    right: screen.x + screen.width,
    top: screen.y,
    bottom: screen.y + screen.height,
  };
  const resized = resizeScreenEdge(screen, edge, at[edge] + delta, MIN_RESIZE_SIZE_PT * viewport.scale);
  return fitInto(shape, box, clampRectToPage(toPdfRect(resized, viewport), viewport.viewBox));
}

type LineEndName = "from" | "to";

function moveLineEnd(
  line: Shape<"line">,
  viewport: PageViewport,
  end: LineEndName,
  dx: number,
  dy: number,
): ShapePlace | null {
  const before = boxAround([[line[end][0] ?? Number.NaN, line[end][1] ?? Number.NaN]]);
  if (before === null) return null;
  const [x, y] = shiftPoint([before[0], before[1]], viewport, dx, dy);
  const [toX, toY] = clampRectToPage([x, y, x, y], viewport.viewBox);
  const isSame = Math.hypot(toX - before[0], toY - before[1]) < SAME_PLACE_PT;
  return isSame ? null : { [end]: [toX, toY] };
}

export type HandleName = ResizeEdge | LineEndName;

export interface ShapeHandle {
  id: HandleName;
  /** The middle of the handle on the screen. */
  x: number;
  y: number;
}

/** The handles of a selected shape: one at each end of a line, one on each
 * side of the others that can change. A note has one size, so it has none. */
export function shapeHandles(shape: ShapeAnnotation, viewport: PageViewport): ShapeHandle[] {
  const box = shapeBox(shape);
  const screen = box && toScreenRect(box, viewport);
  if (screen === null || shape.type === "note") return [];
  if (shape.type === "line") {
    const [from, to] = pointsOf(shape).map(([x, y]) => viewport.convertToViewportPoint(x, y));
    return [
      { id: "from", x: from[0], y: from[1] },
      { id: "to", x: to[0], y: to[1] },
    ];
  }
  const midX = screen.x + screen.width / 2;
  const midY = screen.y + screen.height / 2;
  const across: ShapeHandle[] = [
    { id: "left", x: screen.x, y: midY },
    { id: "right", x: screen.x + screen.width, y: midY },
  ];
  const along: ShapeHandle[] = [
    { id: "top", x: midX, y: screen.y },
    { id: "bottom", x: midX, y: screen.y + screen.height },
  ];
  return [...(screen.width > 0 ? across : []), ...(screen.height > 0 ? along : [])];
}

/** The shape after its handle moved by `dx`, `dy` pixels. `null` when that
 * changes nothing. */
export function dragHandle(
  shape: ShapeAnnotation,
  viewport: PageViewport,
  id: HandleName,
  dx: number,
  dy: number,
): ShapePlace | null {
  if (id === "from" || id === "to") {
    return shape.type === "line" ? moveLineEnd(shape, viewport, id, dx, dy) : null;
  }
  return resizeShape(shape, viewport, id, id === "left" || id === "right" ? dx : dy);
}

/** The outline of a selected shape on the screen, and its target for a drag. */
export function selectionBox(shape: ShapeAnnotation, viewport: PageViewport): ScreenRect | null {
  const box = shapeBox(shape);
  const screen = box && toScreenRect(box, viewport);
  if (screen === null) return null;
  const padX = Math.max(0, MIN_TARGET_PX - screen.width) / 2;
  const padY = Math.max(0, MIN_TARGET_PX - screen.height) / 2;
  return {
    x: screen.x - padX,
    y: screen.y - padY,
    width: screen.width + 2 * padX,
    height: screen.height + 2 * padY,
  };
}

/** One part of the place where a click selects a shape. */
export interface TargetPart {
  path: string;
  filled: boolean;
  /** The width of the pen that a click meets. */
  penPx: number;
}

const boxPath = ({ x, y, width, height }: ScreenRect) => `M${x} ${y}h${width}v${height}h${-width}Z`;

/** Where a click selects a shape: on its paint, or on the whole box of a shape
 * that is hard to hit. Empty for a shape that shows nothing on the page. */
export function shapeTarget(shape: ShapeAnnotation, viewport: PageViewport): TargetPart[] {
  const paint = shapePaint(shape, viewport);
  const screen = selectionBox(shape, viewport);
  if (paint === null || screen === null) return [];
  // The border of a filled shape needs no wider target.
  const isFilled = paint[0].fill !== undefined;
  const isSmall = screen.width <= MIN_TARGET_PX && screen.height <= MIN_TARGET_PX;
  const isThin = screen.width <= MIN_TARGET_PX || screen.height <= MIN_TARGET_PX;
  const isWholeBox = shape.type === "note" || isSmall || (isFilled && isThin);
  if (isWholeBox) return [{ path: boxPath(screen), filled: true, penPx: 0 }];
  return paint.map(({ path, fill, strokeWidth }) => ({
    path,
    filled: fill !== undefined,
    penPx: isFilled || fill !== undefined ? strokeWidth : Math.max(strokeWidth, MIN_TARGET_PX),
  }));
}
