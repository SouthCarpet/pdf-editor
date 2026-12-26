// @vitest-environment node
// Plan 177 A4 parts S and W, N7: a new shape shows on the page as the saved
// file will show it. The oracle is the saved file: the write path of the app
// writes each kind, pdf.js draws it, and the layer must draw the same parts at
// the same place with the same look. pdf.js is also the oracle of the test
// viewport.
import { writeFileSync } from "node:fs";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { blankPdf } from "@/test/blankPdf";
import { pageViewport, viewportTransform } from "@/test/pageViewport";
import { hasRealDisk, RealDisk, type DrawnPage } from "@/test/realDisk";
import { shape } from "@/test/shapeFixtures";
import type { PendingShape } from "../pendingShapeGeometry";
import { shapePaint } from "../pendingShapePaint";

const PAGES = [
  { name: "a normal page", turn: 0, crop: false },
  { name: "a page turned by 90 degrees", turn: 90, crop: false },
  { name: "an offset crop box", turn: 0, crop: true },
  { name: "an offset crop box turned by 90 degrees", turn: 90, crop: true },
  { name: "an offset crop box turned by 180 degrees", turn: 180, crop: true },
  { name: "an offset crop box turned by 270 degrees", turn: 270, crop: true },
] as const;
const MEDIA = [0, 0, 612, 792] as const;
const CROP = [100, 150, 500, 700] as const;
const blankPages = () =>
  blankPdf(PAGES.map(({ turn, crop }) => ({ media: MEDIA, crop: crop ? CROP : MEDIA, turn })));

/** Each kind that pdf.js draws, and each rule of its look. */
const SHAPES: Record<string, PendingShape> = {
  "a highlight with two quads": shape("highlight"),
  "a rectangle": shape("square"),
  "a dashed rectangle": shape("square", { border_style: "dashed" }),
  "a dotted rectangle with a clear fill": shape("square", {
    border_style: "dotted",
    fill_color: [0, 0.6, 1, 0.4],
  }),
  "a rectangle with a border wider than half of it": shape("square", {
    rect: [200, 300, 320, 312],
    border_width: 7,
  }),
  "an ellipse with a clear fill": shape("circle"),
  "a line with an arrow": shape("line"),
  "a dashed line of width 0": shape("line", { width: 0, style: "dashed" }),
  "a flat line with a wide pen": shape("line", { to: [320, 306], width: 8 }),
  "an ink drawing": shape("ink"),
  "a straight ink stroke": shape("ink", { lines: [[[200, 300], [320, 300]]] }),
  "a rounded rectangle": shape("square", { corner_radius: 12 }),
  "a line that points down with two ends": shape("line", {
    from: [320, 340],
    to: [260, 260],
    arrow_start: "closed_arrow",
    arrow_end: "circle",
  }),
  "a line with a square and a diamond": shape("line", { arrow_start: "square", arrow_end: "diamond" }),
  "a line with no length": shape("line", { to: [200, 300], arrow_end: "closed_arrow" }),
  "a note": shape("note"),
  "a key": shape("note", { icon: "key" }),
};
const NAMES = Object.keys(SHAPES);

const toByte = (value: string) => Number(value).toString(16).padStart(2, "0");
const toHex = (css: string | undefined) =>
  css && `#${css.match(/\d+/g)!.map(toByte).join("")}`;

/** The ends of the parts of a path, each one once. */
function corners(points: readonly [number, number][]): string[] {
  const rounded = points.map(([x, y]) => `${(Math.round(x * 10) / 10 || 0).toFixed(1)} ${(Math.round(y * 10) / 10 || 0).toFixed(1)}`);
  return [...new Set(rounded)].sort();
}

/** The point of the layer at the same place, so that rounding is no difference. */
function snap([x, y]: [number, number], among: readonly [number, number][]): [number, number] {
  return among.find(([left, top]) => Math.hypot(left - x, top - y) < 0.05) ?? [x, y];
}

/** `M1 2L3 4C5 6 7 8 9 10Z` ends at 1 2, 3 4 and 9 10. */
function endsOf(path: string): [number, number][] {
  return [...path.matchAll(/[MLC]([^MLCZ]+)/g)].map(([, numbers]) => {
    const [x, y] = numbers.split(" ").slice(-2).map(Number);
    return [x, y];
  });
}

function layerPaths(item: PendingShape, page: DrawnPage, turn: 0 | 90 | 180 | 270) {
  const parts = shapePaint(item, pageViewport({ viewBox: page.viewBox, turn, scale: 2 })) ?? [];
  return parts.map(({ path, fill, stroke, strokeWidth, dash = [], ...look }) => ({
    points: endsOf(path),
    corners: corners(endsOf(path)),
    fill: toHex(fill),
    stroke: toHex(stroke),
    pen: stroke && { width: strokeWidth, dash },
    ...look,
  }));
}

function savedPaths({ paths }: DrawnPage["annotations"][number], layer: ReturnType<typeof layerPaths>) {
  return paths.map(({ points, ...look }, index) => {
    const among = layer[index]?.points ?? [];
    return { points: among, corners: corners(points.map((point) => snap(point, among))), ...look };
  });
}

/** The paint that pdf.js cuts off at the box of the annotation, in pixels. */
function cutOff({ clip, paths }: DrawnPage["annotations"][number]): number {
  const [[x0, y0], [x1, y1]] = clip;
  const [left, right] = [Math.min(x0, x1), Math.max(x0, x1)];
  const [top, bottom] = [Math.min(y0, y1), Math.max(y0, y1)];
  const outside = paths.flatMap(({ points, pen }) =>
    points.flatMap(([x, y]) => {
      const half = (pen?.width ?? 0) / 2;
      return [left - x + half, x + half - right, top - y + half, y + half - bottom];
    }),
  );
  return Math.max(...outside);
}

describe.skipIf(!hasRealDisk())("n7 the layer and the saved file", () => {
  let disk: RealDisk;
  let pages: DrawnPage[];

  beforeAll(async () => {
    disk = new RealDisk();
    const [input, output] = [disk.pathOf("pages.pdf"), disk.pathOf("shapes.pdf")];
    writeFileSync(input, blankPages());
    const annotations = PAGES.flatMap((_, page) =>
      Object.values(SHAPES).map((item) => ({ ...item, page })),
    );
    const answer = await disk.commands.applyAnnotationsCmd({ input, output, annotations, replaced: [], job_id: "" });
    expect(answer.status).toBe("ok");
    pages = disk.drawnPages(output);
  });
  afterAll(() => disk.close());

  it.each(PAGES.map((page, index) => ({ ...page, index })))(
    "n7_each_kind_shows_at_the_place_and_in_the_look_of_the_saved_file on $name",
    ({ index, turn }) => {
      const page = pages[index];
      for (const [at, name] of NAMES.entries()) {
        const layer = layerPaths(SHAPES[name], page, turn);
        expect(layer, name).toEqual(savedPaths(page.annotations[at], layer));
        expect(cutOff(page.annotations[at]), name).toBeLessThan(0.01);
      }
    },
  );

  it("the viewport of the tests is the viewport of pdf.js", () => {
    PAGES.forEach(({ turn, crop }, index) => {
      const { viewBox, transform } = pages[index];
      expect(viewBox).toEqual(crop ? CROP : MEDIA);
      const expected = viewportTransform(viewBox, turn, 2);
      transform.forEach((value, at) => expect(value).toBeCloseTo(expected[at], 6));
    });
  });
});
