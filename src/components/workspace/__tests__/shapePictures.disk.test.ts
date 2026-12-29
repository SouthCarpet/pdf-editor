// @vitest-environment node
// Plan 177 A4 part W, N11, missed case: each kind, dash, line end and note icon
// paints, and paints something of its own, in the two readers of the app. The
// write path is the Rust code of the app. Oracle: the plan ("three readers must
// show the same"; the third one, Ghostscript, was compared by hand) and an
// empty page, on which each item must leave paint.
import { writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { BorderStyle, LineEnd, NoteIcon } from "@/bindings";
import { blankPdf, type BlankPage } from "@/test/blankPdf";
import { differentPixels, hasMutool, pagePictures, type Picture } from "@/test/pdfPictures";
import { hasRealDisk, RealDisk } from "@/test/realDisk";
import { shape } from "@/test/shapeFixtures";
import type { PendingShape } from "../pendingShapeGeometry";

const DASHES: BorderStyle[] = ["solid", "dashed", "dotted"];
const ENDS: LineEnd[] = ["open_arrow", "closed_arrow", "diamond", "square", "circle"];
const ICONS: NoteIcon[] = ["comment", "check", "cross", "key", "note", "insert"];
const plainLine = (changes: object) => shape("line", { arrow_end: "none", ...changes });
const flat: Parameters<typeof shape<"ink">>[1] = { lines: [[[200, 320], [320, 320]]] };
const upright: Parameters<typeof shape<"ink">>[1] = { lines: [[[260, 300], [260, 340]]] };

/** Every item is inside x 190 to 330 and y 250 to 350, one item on each page. */
const ITEMS: [string, PendingShape][] = [
  ["highlight", shape("highlight")],
  ["ink", shape("ink")],
  ["flat ink", shape("ink", flat)],
  ["upright ink", shape("ink", upright)],
  ["flat line", plainLine({ to: [320, 300] })],
  ["upright line", plainLine({ to: [200, 340] })],
  ...DASHES.flatMap((dash): [string, PendingShape][] => [
    [`${dash} rectangle`, shape("square", { border_style: dash })],
    [`${dash} ellipse`, shape("circle", { border_style: dash })],
    [`${dash} line`, plainLine({ style: dash })],
  ]),
  ...ENDS.flatMap((end): [string, PendingShape][] => [
    [`${end} at the start`, plainLine({ arrow_start: end })],
    [`${end} at the end`, plainLine({ arrow_end: end })],
  ]),
  ...ICONS.map((icon): [string, PendingShape] => [`note ${icon}`, shape("note", { icon })]),
];
const OFFSET: BlankPage = { media: [0, 0, 612, 792], crop: [180, 240, 340, 360] };
const PAGES: Record<string, BlankPage> = {
  "a normal page": { media: [180, 240, 340, 360] },
  "a page turned by 90 degrees with an offset box": { ...OFFSET, turn: 90 },
  "a page turned by 180 degrees with an offset box": { ...OFFSET, turn: 180 },
  "a page turned by 270 degrees with an offset box": { ...OFFSET, turn: 270 },
};

describe.skipIf(!hasRealDisk())("the picture of a saved shape", () => {
  let disk: RealDisk;
  beforeAll(() => { disk = new RealDisk(); });
  afterAll(() => disk.close());

  async function savedItems(name: string, page: BlankPage): Promise<string> {
    const [input, output] = [disk.pathOf(`${name}-blank.pdf`), disk.pathOf(`${name}.pdf`)];
    // The last page stays empty.
    writeFileSync(input, blankPdf([...ITEMS, null].map(() => page)));
    const annotations = ITEMS.map(([, item], index) => ({ ...item, page: index }));
    const answer = await disk.commands.applyAnnotationsCmd({ input, output, annotations, replaced: [], job_id: "" });
    expect(answer.status).toBe("ok");
    return output;
  }

  /** The names of the items that look like the empty page or like another one. */
  function withNoLookOfTheirOwn(pictures: Picture[]): string[] {
    const names = [...ITEMS.map(([name]) => name), "the empty page"];
    return names.flatMap((name, index) =>
      names.slice(index + 1).flatMap((other, step) =>
        differentPixels(pictures[index], pictures[index + 1 + step]) < 12 ? [`${name} = ${other}`] : [],
      ),
    );
  }

  it.each(Object.entries(PAGES))(
    "n11_each_kind_dash_end_and_icon_paints_in_pdfjs_and_mutool on %s",
    async (name, page) => {
      const file = await savedItems(name, page);
      const pdfjs = pagePictures("pdfjs", file, dirname(file));
      expect(pdfjs).toHaveLength(ITEMS.length + 1);
      expect(withNoLookOfTheirOwn(pdfjs)).toEqual([]);
      if (!hasMutool()) return;

      const mutool = pagePictures("mutool", file, dirname(file));
      expect(withNoLookOfTheirOwn(mutool)).toEqual([]);
      const different = ITEMS.map(([item], index) => [item, differentPixels(pdfjs[index], mutool[index])] as const);
      // The two readers smooth the edges in another way, and along a curve the
      // dashes move by a part of a pixel. The round dots of the ellipse have the
      // most edges: 109 pixels, and another dash or pen there gives 1,800 or more.
      // On a turned page mutool keeps a note upright and hangs it from its upper
      // left corner (PDF 32000-1, 12.5.6.4). pdf.js turns it with the page.
      const compared = page.turn ? different.filter(([item]) => !item.startsWith("note ")) : different;
      const most = (item: string) => (item === "dotted ellipse" ? 200 : 100);
      expect(compared.filter(([item, count]) => count > most(item))).toEqual([]);
    },
    60_000,
  );
});
