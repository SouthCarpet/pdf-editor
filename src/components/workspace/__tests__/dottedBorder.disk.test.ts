// @vitest-environment node
// Plan 177 A6, call 21: a dotted border shows round dots of one size, also a
// thick one. Before, the file had flat ticks of 1 pt across the whole border.
// The write path is the Rust code of the app. The three readers draw the file,
// and the dots are measured in the pictures.
import { writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { blankPdf } from "@/test/blankPdf";
import { hasGhostscript, hasMutool, pagePictures, type Picture, type Reader } from "@/test/pdfPictures";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { shape } from "@/test/shapeFixtures";

const ZOOM = 8;
const LOOK = { rect: [200, 300, 320, 340], border_style: "dotted", fill_color: null } as const;
// The rectangle has 320 pt around it and the ellipse 267.3 pt: one dot for each
// two widths of the border.
const CASES = [
  { kind: "square", width: 1, dots: 160 },
  { kind: "square", width: 3, dots: 53 },
  { kind: "square", width: 8, dots: 20 },
  { kind: "circle", width: 1, dots: 134 },
  { kind: "circle", width: 3, dots: 45 },
  { kind: "circle", width: 8, dots: 17 },
] as const;

interface Dot {
  width: number;
  height: number;
  area: number;
}

/** The painted parts of a picture that do not touch each other. */
function dotsOf({ width, height, rgb }: Picture): Dot[] {
  // More than half painted. The page is white and the border is red or blue.
  const isPaint = (at: number) => Math.min(rgb[at * 3], rgb[at * 3 + 1], rgb[at * 3 + 2]) < 128;
  const seen = new Uint8Array(width * height);
  const dots: Dot[] = [];
  for (let start = 0; start < seen.length; start += 1) {
    if (seen[start] || !isPaint(start)) continue;
    seen[start] = 1;
    const pixels = [start];
    for (const at of pixels) {
      for (const next of [at - 1, at + 1, at - width, at + width]) {
        if (next < 0 || next >= seen.length || seen[next] || !isPaint(next)) continue;
        seen[next] = 1;
        pixels.push(next);
      }
    }
    const across = pixels.map((at) => at % width);
    const down = pixels.map((at) => Math.floor(at / width));
    const extent = (places: number[]) => Math.max(...places) - Math.min(...places) + 1;
    dots.push({ width: extent(across), height: extent(down), area: pixels.length });
  }
  return dots;
}

describe.skipIf(!hasRealDisk())("the dots of a dotted border", () => {
  let disk: RealDisk;
  let file: string;
  beforeAll(async () => {
    disk = new RealDisk();
    const [input, output] = [disk.pathOf("blank.pdf"), disk.pathOf("dots.pdf")];
    writeFileSync(input, blankPdf(CASES.map(() => ({ media: [180, 280, 340, 360] }))));
    const annotations = CASES.map(({ kind, width }, page) => ({
      ...shape(kind, { ...LOOK, rect: [...LOOK.rect], border_width: width }),
      page,
    }));
    const answer = await disk.commands.applyAnnotationsCmd({ input, output, annotations, replaced: [], job_id: "" });
    expect(answer.status).toBe("ok");
    file = output;
  });
  afterAll(() => disk.close());

  const READERS: [Reader, boolean][] = [
    ["pdfjs", true],
    ["mutool", hasMutool()],
    ["ghostscript", hasGhostscript()],
  ];
  it.each(READERS.filter(([, isHere]) => isHere))(
    "the_dots_are_round_and_of_one_size_at_1_3_and_8_pt in %s",
    (reader) => {
      const pictures = pagePictures(reader, file, dirname(file), ZOOM);
      expect(pictures).toHaveLength(CASES.length);
      CASES.forEach(({ kind, width, dots }, page) => {
        const found = dotsOf(pictures[page]);
        const name = `${kind}, ${width} pt`;
        expect(found.length, name).toBe(dots);
        const size = width * ZOOM;
        const circle = (Math.PI / 4) * size * size;
        // One or two pixels of smoothing. A square has 27 % more area.
        const slack = Math.max(2, size * 0.06);
        const wrong = found.filter(
          (dot) =>
            Math.abs(dot.width - size) > slack ||
            Math.abs(dot.height - size) > slack ||
            Math.abs(dot.area / circle - 1) > 0.2,
        );
        expect(wrong, name).toEqual([]);
      });
    },
    60_000,
  );
});
