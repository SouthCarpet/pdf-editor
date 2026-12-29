// Pictures of the pages of a PDF file, from the readers of the app: pdf.js,
// which draws the page view, mutool, which draws Print and the thumbnails, and
// Ghostscript, which Compress uses and which is also in many printers.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const MUTOOL = resolve("src-tauri/resources/mupdf/mutool.exe");
const GHOSTSCRIPT = resolve("src-tauri/resources/ghostscript/bin/gswin64c.exe");

export interface Picture {
  width: number;
  height: number;
  /** Red, green and blue of each pixel. */
  rgb: Uint8Array;
}

const DRAW_PAGES = `
  import { readFileSync, writeFileSync } from "node:fs";
  import { getDocument } from "pdfjs-dist/legacy/build/pdf.mjs";
  const [, file, folder, zoom] = process.argv;
  const pdf = await getDocument({ data: new Uint8Array(readFileSync(file)), verbosity: 0 }).promise;
  for (let number = 1; number <= pdf.numPages; number += 1) {
    const page = await pdf.getPage(number);
    const viewport = page.getViewport({ scale: Number(zoom) });
    const { canvas, context } = pdf.canvasFactory.create(viewport.width, viewport.height);
    await page.render({ canvasContext: context, canvas, viewport }).promise;
    const { width, height } = canvas;
    const { data } = context.getImageData(0, 0, width, height);
    const rgb = Buffer.alloc(width * height * 3);
    for (let at = 0; at < width * height; at += 1) rgb.set(data.subarray(at * 4, at * 4 + 3), at * 3);
    const name = String(number).padStart(3, "0");
    writeFileSync(folder + "/pdfjs-" + name + ".ppm", Buffer.concat([Buffer.from("P6\\n" + width + " " + height + "\\n255\\n"), rgb]));
  }
`;

const READERS = {
  pdfjs: (file: string, folder: string, zoom: number) =>
    execFileSync(process.execPath, ["--input-type=module", "-e", DRAW_PAGES, file, folder, String(zoom)]),
  mutool: (file: string, folder: string, zoom: number) =>
    execFileSync(MUTOOL, ["draw", "-q", "-r", String(72 * zoom), "-c", "rgb", "-F", "pnm", "-o", join(folder, "mutool-%03d.ppm"), file]),
  ghostscript: (file: string, folder: string, zoom: number) =>
    execFileSync(GHOSTSCRIPT, [
      "-q", "-dBATCH", "-dNOPAUSE", "-sDEVICE=ppmraw", "-dGraphicsAlphaBits=4", `-r${72 * zoom}`,
      `-sOutputFile=${join(folder, "ghostscript-%03d.ppm")}`, file,
    ]),
};
export type Reader = keyof typeof READERS;

/** mutool comes with the sidecars, which a CI job without them does not have. */
export const hasMutool = () => existsSync(MUTOOL);
export const hasGhostscript = () => existsSync(GHOSTSCRIPT);

function readPpm(path: string): Picture {
  const file = readFileSync(path);
  // Ghostscript writes a comment after the first line.
  const [head, width, height] = /^P6\s+(?:#[^\n]*\n)?(\d+)\s+(\d+)\s+255\s/.exec(file.toString("latin1", 0, 160))!;
  return { width: Number(width), height: Number(height), rgb: file.subarray(head.length) };
}

/** One picture for each page of `file`. `folder` takes the picture files. */
export function pagePictures(reader: Reader, file: string, folder: string, zoom = 2): Picture[] {
  READERS[reader](file, folder, zoom);
  const names = readdirSync(folder).filter((name) => name.startsWith(`${reader}-`));
  return names.sort().map((name) => readPpm(join(folder, name)));
}

/** How many pixels are clearly different. */
export function differentPixels(left: Picture, right: Picture): number {
  if (left.width !== right.width || left.height !== right.height) {
    throw new Error(`${left.width} x ${left.height} and ${right.width} x ${right.height}`);
  }
  let count = 0;
  for (let at = 0; at < left.rgb.length; at += 3) {
    const distance = Math.max(
      Math.abs(left.rgb[at] - right.rgb[at]),
      Math.abs(left.rgb[at + 1] - right.rgb[at + 1]),
      Math.abs(left.rgb[at + 2] - right.rgb[at + 2]),
    );
    if (distance > 100) count += 1;
  }
  return count;
}
