// The save flow on real PDF files, through the Rust write path of the app.
// `src-tauri/examples/save_steps.rs` answers the commands; `cargo test`
// builds it. Where it is not built (a CI job without Rust), the tests skip,
// unless PDF_EDITOR_REQUIRE_SAVE_STEPS says that it must be there.
import { execFileSync, spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { vi } from "vitest";
import type { FormField } from "@/bindings";
import { debugBuild } from "./buildFolder";
import { ocrResult, ok, recordCommands, type SaveCommands, type SaveDisk } from "./saveDisk";
import { scanPdf, type PageKind } from "./scanPdf";

const PROGRAM = debugBuild("examples/save_steps.exe");
const SAMPLE = resolve("src-tauri/tests/fixtures/pdfs/sample.pdf");
const SIGNED = resolve("src-tauri/tests/fixtures/signed/pyhanko-rsa.pdf");

/** Prints the text of each page as JSON. It has a process of its own, because
 * pdf.js needs `DOMMatrix`, which jsdom does not have. */
const PAGE_TEXTS = `
  import { readFileSync } from "node:fs";
  import { getDocument } from "pdfjs-dist/legacy/build/pdf.mjs";
  const data = new Uint8Array(readFileSync(process.argv[1]));
  const pdf = await getDocument({ data, verbosity: 0 }).promise;
  const texts = [];
  for (let number = 1; number <= pdf.numPages; number += 1) {
    const { items } = await (await pdf.getPage(number)).getTextContent();
    texts.push(items.map((item) => item.str.trim()).filter(Boolean).join(" "));
  }
  console.log(JSON.stringify(texts));
`;

/** Prints how many pictures the content of each page draws. The pictures of
 * annotations do not count. */
const PAGE_PICTURES = `
  import { readFileSync } from "node:fs";
  import { getDocument, OPS } from "pdfjs-dist/legacy/build/pdf.mjs";
  const data = new Uint8Array(readFileSync(process.argv[1]));
  const pdf = await getDocument({ data, verbosity: 0 }).promise;
  const counts = [];
  for (let number = 1; number <= pdf.numPages; number += 1) {
    const { fnArray } = await (await pdf.getPage(number)).getOperatorList();
    const first = fnArray.indexOf(OPS.beginAnnotation);
    const content = first < 0 ? fnArray : fnArray.slice(0, first);
    counts.push(content.filter((step) => step === OPS.paintImageXObject).length);
  }
  console.log(JSON.stringify(counts));
`;

/** 4 x 2 pixels: the left half is red, the right half is transparent. */
const PICTURE =
  "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAYAAAB/qH1jAAAAE0lEQVR4nGM4wcDwH4QZYABdAACUJAcdfRFHXAAAAABJRU5ErkJggg==";

/** One path that pdf.js draws for an annotation: where its parts end on the
 * page image at zoom 2, and how it looks. */
export interface DrawnPath {
  points: [number, number][];
  stroke?: string;
  fill?: string;
  /** Of a stroke, in pixels. */
  pen?: { width: number; dash: number[] };
  round: boolean;
  opacity: number;
  multiply: boolean;
}

export interface DrawnPage {
  viewBox: number[];
  transform: number[];
  /** In the order of the page. Nothing shows outside `clip`: two corners. */
  annotations: { clip: [number, number][]; paths: DrawnPath[] }[];
}

/** Prints what pdf.js draws for the annotations of each page. */
const DRAWN_PAGES = `
  import { readFileSync } from "node:fs";
  import { getDocument, OPS, Util } from "pdfjs-dist/legacy/build/pdf.mjs";
  const data = new Uint8Array(readFileSync(process.argv[1]));
  const pdf = await getDocument({ data, verbosity: 0 }).promise;
  const LENGTH = [2, 2, 6, 4, 0];
  const pages = [];
  for (let number = 1; number <= pdf.numPages; number += 1) {
    const page = await pdf.getPage(number);
    const viewport = page.getViewport({ scale: 2 });
    const { fnArray, argsArray } = await page.getOperatorList();
    const annotations = [];
    const START = { opacity: 1, multiply: false, round: false, width: 1, dash: [] };
    let look;
    let saved = [];
    let transform;
    const steps = {
      [OPS.beginAnnotation]: ([, rect, toPage, matrix]) => {
        look = { ...START };
        saved = [];
        transform = viewport.transform;
        const clip = [toImage(rect[0], rect[1]), toImage(rect[2], rect[3])];
        transform = Util.transform(viewport.transform, Util.transform(toPage, matrix));
        annotations.push({ clip, paths: [] });
      },
      [OPS.endAnnotation]: () => { look = undefined; },
      [OPS.save]: () => { saved.push({ ...look }); },
      [OPS.restore]: () => { look = saved.pop(); },
      [OPS.setGState]: ([entries]) => {
        const state = Object.fromEntries(entries);
        look.opacity = state.ca ?? state.CA ?? 1;
        look.multiply = state.BM === "multiply";
      },
      [OPS.setLineWidth]: ([width]) => { look.width = width * viewport.scale; },
      [OPS.setLineCap]: ([cap]) => { look.round = cap === 1; },
      [OPS.setDash]: ([dash]) => { look.dash = dash.map((length) => length * viewport.scale); },
      [OPS.setStrokeRGBColor]: ([color]) => { look.stroke = color; },
      [OPS.setFillRGBColor]: ([color]) => { look.fill = color; },
      [OPS.constructPath]: ([paint, [path]]) => {
        const points = [];
        for (let at = 0; path && at < path.length; at += 1 + LENGTH[path[at]]) {
          const end = at + 1 + LENGTH[path[at]];
          if (end === at + 1) continue;
          points.push(toImage(path[end - 2], path[end - 1]));
        }
        if (points.length === 0) return;
        const { opacity, multiply, round, width, dash, fill, stroke } = look;
        const color = paint === OPS.fill ? { fill } : { stroke, pen: { width, dash } };
        annotations.at(-1).paths.push({ points, ...color, round, opacity, multiply });
      },
    };
    function toImage(x, y) {
      const [a, b, c, d, e, f] = transform;
      return [a * x + c * y + e, b * x + d * y + f];
    }
    fnArray.forEach((step, index) => {
      if (look !== undefined || step === OPS.beginAnnotation) steps[step]?.(argsArray[index]);
    });
    pages.push({ viewBox: viewport.viewBox, transform: viewport.transform, annotations });
  }
  console.log(JSON.stringify(pages));
`;

function runPdfJs<T>(program: string, path: string): T {
  const args = ["--input-type=module", "-e", program, path];
  return JSON.parse(execFileSync(process.execPath, args, { encoding: "utf8" })) as T;
}

export function hasRealDisk(): boolean {
  if (existsSync(PROGRAM)) return true;
  if (process.env.PDF_EDITOR_REQUIRE_SAVE_STEPS === "1") throw new Error(`no ${PROGRAM}`);
  return false;
}

type Answer = { status: "ok"; data: never } | { status: "error"; error: never };

export class RealDisk implements SaveDisk {
  private readonly root = mkdtempSync(join(tmpdir(), "save-steps-"));
  private readonly work = this.folder("work");
  private readonly base = this.folder("base-copies");
  private readonly user = this.folder("user");
  private readonly program: ChildProcessWithoutNullStreams = spawn(PROGRAM);
  private readonly waiting = new Map<number, (answer: Answer) => void>();
  private serial = 0;

  constructor() {
    createInterface({ input: this.program.stdout }).on("line", (line) => {
      const { id, ...answer } = JSON.parse(line) as Answer & { id: number };
      this.waiting.get(id)?.(answer as Answer);
      this.waiting.delete(id);
    });
  }

  private folder(name: string): string {
    const path = join(this.root, name);
    mkdirSync(path);
    return path;
  }

  private call(call: string, args: unknown): Promise<Answer> {
    const id = ++this.serial;
    return new Promise((done) => {
      this.waiting.set(id, done);
      this.program.stdin.write(`${JSON.stringify({ id, call, args })}\n`);
    });
  }

  private async value<T>(call: string, args: unknown): Promise<T> {
    const answer = await this.call(call, args);
    if (answer.status === "error") throw new Error(JSON.stringify(answer.error));
    return answer.data;
  }

  readonly commands: SaveCommands = {
    ...recordCommands(new Map()),
    applyAnnotationsCmd: vi.fn((args) => this.call("applyAnnotations", args)),
    readFormFieldsCmd: vi.fn((path) => this.call("readFormFields", path)),
    setFormValuesCmd: vi.fn((args) => this.call("setFormValues", args)),
    workFilePath: vi.fn(async (label) => ok(join(this.work, `${label}-${++this.serial}.pdf`))),
    deleteWorkFiles: vi.fn(async (paths) => {
      for (const path of paths) rmSync(path, { force: true });
      return ok(null);
    }),
    saveDocument: vi.fn((source, target, expected) =>
      this.call("saveDocument", { work: this.work, source, target, expected }),
    ),
    makeBaseCopy: vi.fn((source) => this.call("makeBaseCopy", { dir: this.base, source })),
    deleteBaseCopy: vi.fn((path) => this.call("deleteBaseCopy", { dir: this.base, path })),
    fileStamp: vi.fn((path) => this.call("fileStamp", path)),
    signatureState: vi.fn((path) => this.call("signatureState", path)),
    signedFileIsKept: vi.fn((path, last_save) =>
      this.call("signedFileIsKept", { path, last_save }),
    ),
    ocrPdfCmd: vi.fn(async ({ input, output, options }, channel) => {
      const answer = await this.call("ocr", { input, output, pages: options.pages ?? "all" });
      if (answer.status === "error") return answer;
      const { read, skipped } = answer.data as { read: number[]; skipped: number };
      channel.onmessage({ done: read.length, total: read.length });
      return ok(ocrResult(output, read, skipped));
    }),
    cancelJob: vi.fn(async () => ok(null)),
    stampPagesCmd: vi.fn((args) => this.call("stampPages", args)),
  };

  async addPdf(name: string, withField = false): Promise<string> {
    return this.addFile(name, withField, (path) => copyFileSync(SAMPLE, path));
  }

  async addSigned(name: string): Promise<string> {
    const path = this.pathOf(name);
    copyFileSync(SIGNED, path);
    return path;
  }

  snapshot(path: string): string {
    const { mtimeMs, birthtimeMs, mode, ino } = statSync(path);
    const bytes = readFileSync(path).toString("base64");
    return JSON.stringify({ bytes, mtimeMs, birthtimeMs, mode, ino });
  }

  async addScan(name: string, pages: readonly PageKind[], withField = false): Promise<string> {
    return this.addFile(name, withField, (path) => writeFileSync(path, scanPdf(pages)));
  }

  private async addFile(
    name: string,
    withField: boolean,
    write: (path: string) => void,
  ): Promise<string> {
    const path = this.pathOf(name);
    if (!withField) {
      write(path);
      return path;
    }
    const plain = this.pathOf(`plain-${name}`);
    write(plain);
    const field = {
      type: "form_field",
      page: 0,
      rect: [100, 600, 240, 622],
      name: "Name",
      kind: "text",
      multiline: false,
      font_size: 12,
    };
    const args = { input: plain, output: path, annotations: [field], replaced: [], job_id: "" };
    await this.value("applyAnnotations", args);
    return path;
  }

  async addPicture(name: string): Promise<string> {
    const path = this.pathOf(name);
    writeFileSync(path, Buffer.from(PICTURE, "base64"));
    return path;
  }

  pathOf(name: string): string {
    return join(this.user, name);
  }

  /** Without the widget of the field, which is an annotation too. */
  async contents(path: string): Promise<string[]> {
    const texts = await this.value<string[]>("contents", path);
    return texts.filter((text) => text !== "Widget");
  }

  /** Read with pdf.js, so not with the library that wrote the file. */
  async pageTexts(path: string): Promise<string[]> {
    return runPdfJs(PAGE_TEXTS, path);
  }

  async pagePictures(path: string): Promise<number[]> {
    return runPdfJs(PAGE_PICTURES, path);
  }

  /** What the page view of the app draws for the annotations of a file. */
  drawnPages(path: string): DrawnPage[] {
    return runPdfJs(DRAWN_PAGES, path);
  }

  /** `(page, text)` of each text that Edit Text lists. */
  textRuns(path: string): Promise<[number, string][]> {
    return this.value("textRuns", path);
  }

  workFiles(): string[] {
    return readdirSync(this.work);
  }

  baseCopies(): string[] {
    return readdirSync(this.base);
  }

  async field(path: string) {
    const [{ id, value }] = await this.value<FormField[]>("readFormFields", path);
    return { id, value };
  }

  async changeOutside(path: string): Promise<void> {
    utimesSync(path, new Date(), new Date(Date.now() + 5_000));
  }

  async remove(path: string): Promise<void> {
    rmSync(path);
  }

  exists(path: string): boolean {
    return existsSync(path);
  }

  close(): void {
    this.program.stdin.end();
    rmSync(this.root, { recursive: true, force: true });
  }
}
