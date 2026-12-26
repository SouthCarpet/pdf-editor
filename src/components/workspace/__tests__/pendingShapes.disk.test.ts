// @vitest-environment node
// Plan 177 A4 part S, N7: a new shape shows on the page as the saved file will
// show it. The oracle is the saved file: the write path of the app writes each
// kind, pdf.js draws it, and the layer must draw the same parts at the same
// place with the same look. pdf.js is also the oracle of the test viewport.
import { writeFileSync } from "node:fs";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { pageViewport, viewportTransform } from "@/test/pageViewport";
import { hasRealDisk, RealDisk, type DrawnPage } from "@/test/realDisk";
import { shape } from "@/test/shapeFixtures";
import type { ScreenRect } from "../detectedFieldGeometry";
import { shapePaint, type PendingShape } from "../pendingShapeGeometry";

const PAGES = [
  { name: "a normal page", turn: 0, crop: false },
  { name: "a page turned by 90 degrees", turn: 90, crop: false },
  { name: "an offset crop box", turn: 0, crop: true },
  { name: "an offset crop box turned by 90 degrees", turn: 90, crop: true },
  { name: "an offset crop box turned by 180 degrees", turn: 180, crop: true },
  { name: "an offset crop box turned by 270 degrees", turn: 270, crop: true },
] as const;
const CROP = [100, 150, 500, 700];

function pagesPdf(): string {
  const kids = PAGES.map((_, index) => `${index + 3} 0 R`).join(" ");
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    `<< /Type /Pages /Kids [${kids}] /Count ${PAGES.length} >>`,
    ...PAGES.map(({ turn, crop }) =>
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] ${crop ? `/CropBox [${CROP.join(" ")}]` : ""} /Rotate ${turn} >>`),
  ];
  let file = "%PDF-1.7\n";
  const offsets = objects.map((object, index) => {
    const offset = file.length;
    file += `${index + 1} 0 obj\n${object}\nendobj\n`;
    return String(offset).padStart(10, "0");
  });
  const rows = offsets.map((offset) => `${offset} 00000 n \n`).join("");
  return `${file}xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${rows}trailer << /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${file.length}\n%%EOF\n`;
}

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

/** `M1 2L3 4A5 6 0 0 1 7 8Z` ends at 1 2, 3 4 and 7 8. */
function endsOf(path: string): [number, number][] {
  return [...path.matchAll(/[MLA]([^MLAZ]+)/g)].map(([, numbers]) => {
    const [x, y] = numbers.split(" ").slice(-2).map(Number);
    return [x, y];
  });
}

function layerPaths(item: PendingShape, page: DrawnPage, turn: 0 | 90 | 180 | 270) {
  const paint = shapePaint(item, pageViewport({ viewBox: page.viewBox, turn, scale: 2 }));
  return (paint?.paths ?? []).map((path) => ({
    corners: corners(endsOf(path)),
    stroke: toHex(paint!.stroke),
    fill: toHex(paint!.fill),
    width: paint!.strokeWidth || undefined,
    opacity: paint!.opacity,
    multiply: paint!.multiply ?? false,
    clip: paint!.clip && corners(cornersOf(paint!.clip)),
  }));
}

const cornersOf = ({ x, y, width, height }: ScreenRect): [number, number][] => [
  [x, y],
  [x + width, y + height],
];

/** What shows of an annotation. Only an ink drawing is wider than its clip. */
function savedPaths({ clip, paths }: DrawnPage["annotations"][number], isInk: boolean) {
  const [[x0, y0], [x1, y1]] = clip;
  if (x0 === x1 || y0 === y1) return [];
  const box = { x: Math.min(x0, x1), y: Math.min(y0, y1), width: Math.abs(x1 - x0), height: Math.abs(y1 - y0) };
  return paths.map(({ points, stroke, fill, width, opacity, multiply }) => ({
    corners: corners(points),
    stroke,
    fill,
    width,
    opacity,
    multiply,
    clip: isInk ? corners(cornersOf(box)) : undefined,
  }));
}

describe.skipIf(!hasRealDisk())("n7 the layer and the saved file", () => {
  let disk: RealDisk;
  let pages: DrawnPage[];

  beforeAll(async () => {
    disk = new RealDisk();
    const [input, output] = [disk.pathOf("pages.pdf"), disk.pathOf("shapes.pdf")];
    writeFileSync(input, pagesPdf());
    const annotations = PAGES.flatMap((_, page) =>
      [...Object.values(SHAPES), shape("note")].map((item) => ({ ...item, page })),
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
      const layer = NAMES.map((name) => [name, layerPaths(SHAPES[name], page, turn)]);
      const saved = NAMES.map((name, at) => [name, savedPaths(page.annotations[at], SHAPES[name].type === "ink")]);
      expect(layer).toEqual(saved);
    },
  );

  // The page view draws no icon for a saved note. The layer shows the note, or
  // the user could not move it. The report of part S names this difference.
  it("a saved note draws nothing in the page view", () => {
    expect(pages.map(({ annotations }) => annotations[NAMES.length].paths)).toEqual(PAGES.map(() => []));
  });

  it("the viewport of the tests is the viewport of pdf.js", () => {
    PAGES.forEach(({ turn, crop }, index) => {
      const { viewBox, transform } = pages[index];
      expect(viewBox).toEqual(crop ? CROP : [0, 0, 612, 792]);
      const expected = viewportTransform(viewBox, turn, 2);
      transform.forEach((value, at) => expect(value).toBeCloseTo(expected[at], 6));
    });
  });
});
