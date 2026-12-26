// The viewport of pdf.js for tests. The real class needs `DOMMatrix`, which
// jsdom does not have. `pendingShapes.disk.test.ts` compares this one with the
// real one, for each turn and for a page box that does not start at 0.
import type { PageViewport } from "pdfjs-dist";

type Turn = 0 | 90 | 180 | 270;
type Matrix = [number, number, number, number, number, number];

/** The directions of the PDF axes on the screen: `[a, b, c, d]`. */
const TURNS: Record<Turn, [number, number, number, number]> = {
  0: [1, 0, 0, -1],
  90: [0, 1, 1, 0],
  180: [-1, 0, 0, 1],
  270: [0, -1, -1, 0],
};

export function viewportTransform(viewBox: number[], turn: Turn, scale: number): Matrix {
  const [x0, y0, x1, y1] = viewBox;
  const [a, b, c, d] = TURNS[turn].map((value) => value * scale);
  const [width, height] = a === 0 ? [y1 - y0, x1 - x0] : [x1 - x0, y1 - y0];
  const [middleX, middleY] = [(x0 + x1) / 2, (y0 + y1) / 2];
  return [
    a,
    b,
    c,
    d,
    (width * scale) / 2 - a * middleX - c * middleY,
    (height * scale) / 2 - b * middleX - d * middleY,
  ];
}

export function pageViewport({
  viewBox = [0, 0, 612, 792],
  turn = 0 as Turn,
  scale = 1,
} = {}): PageViewport {
  const [a, b, c, d, e, f] = viewportTransform(viewBox, turn, scale);
  const [x0, y0, x1, y1] = viewBox;
  const toScreen = (x: number, y: number) => [a * x + c * y + e, b * x + d * y + f];
  const isTurned = a === 0;
  return {
    viewBox,
    scale,
    rotation: turn,
    width: (isTurned ? y1 - y0 : x1 - x0) * scale,
    height: (isTurned ? x1 - x0 : y1 - y0) * scale,
    convertToViewportPoint: toScreen,
    convertToViewportRectangle: ([left, bottom, right, top]: number[]) => [
      ...toScreen(left, bottom),
      ...toScreen(right, top),
    ],
    convertToPdfPoint: (x: number, y: number) => {
      const determinant = a * d - b * c;
      return [
        (d * (x - e) - c * (y - f)) / determinant,
        (a * (y - f) - b * (x - e)) / determinant,
      ];
    },
  } as unknown as PageViewport;
}
