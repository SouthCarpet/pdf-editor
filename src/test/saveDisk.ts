// The files of the save flow for tests (plan 177 A3 P4). A test asserts what
// a saved file holds, not which command ran.
//
// Two disks have the same interface. `FakeDisk` is a small model in memory
// for the tests of the order and the timing. `RealDisk` (`realDisk.ts`) runs
// the Rust write path of the app on real PDF files. The tests of
// `timedSave.disk.test.tsx` run on both, so the model cannot drift away.
//
//   const commandFakes = vi.hoisted(() => ({}));
//   vi.mock("@/bindings", () => ({ commands: commandFakes }));
//   beforeEach(() => Object.assign(commandFakes, disk.commands));
import { vi, type Mock } from "vitest";
import type { Annotation, commands, FileStamp, OcrPages, OcrResult } from "@/bindings";
import { TYPED, type PageKind } from "./scanPdf";

type Commands = typeof commands;
/** The commands that a save, a timed save and a recovery call. */
export type SaveCommand =
  | "applyAnnotationsCmd"
  | "readFormFieldsCmd"
  | "setFormValuesCmd"
  | "workFilePath"
  | "deleteWorkFiles"
  | "saveDocument"
  | "makeBaseCopy"
  | "deleteBaseCopy"
  | "fileStamp"
  | "signatureState"
  | "signedFileIsKept"
  | "autosavePut"
  | "autosaveGet"
  | "autosaveDelete"
  | "ocrPdfCmd"
  | "stampPagesCmd"
  | "cancelJob";

export type SaveCommands = { [Name in SaveCommand]: Mock<Commands[Name]> };

export interface SaveDisk {
  commands: SaveCommands;
  /** A user file with one page, an optional text field "Name" and no
   * annotation. Gives its path. */
  addPdf: (name: string, withField?: boolean) => Promise<string>;
  /** A user file with one page and a right signature over the whole file. */
  addSigned: (name: string) => Promise<string>;
  /** The bytes and the times of the file as one text, to show that no save
   * touched it. */
  snapshot: (path: string) => string;
  /** A user file with these pages, for OCR. */
  addScan: (name: string, pages: readonly PageKind[], withField?: boolean) => Promise<string>;
  /** A path in the folder of the user, for a file that a save makes. */
  pathOf: (name: string) => string;
  /** A picture of the library. Gives its path. */
  addPicture: (name: string) => Promise<string>;
  /** The text of each annotation in the file. */
  contents: (path: string) => Promise<string[]>;
  /** The text of each page, without the annotations. OCR writes the words
   * `ocr page <number>`. */
  pageTexts: (path: string) => Promise<string[]>;
  /** How many pictures the content of each page draws. */
  pagePictures: (path: string) => Promise<number[]>;
  /** The work files that are on the disk now. */
  workFiles: () => string[];
  /** The base copies that are on the disk now. */
  baseCopies: () => string[];
  /** The value of the field "Name" and the id that the app knows it by. */
  field: (path: string) => Promise<{ id: string; value: string | null }>;
  /** Another program writes a new version of the file. */
  changeOutside: (path: string) => Promise<void>;
  remove: (path: string) => Promise<void>;
  exists: (path: string) => boolean;
}

export const ok = <T>(data: T) => ({ status: "ok" as const, data });
export const failure = (key: string, detail: string) => ({
  status: "error" as const,
  error: { key, data: { detail } } as never,
});

/** The recovery records of the app database, by document. They stay when a
 * test starts the app again. */
export function recordCommands(records: Map<string, string>) {
  return {
    autosavePut: vi.fn(async (path: string, json: string) => {
      records.set(path, json);
      return ok(null);
    }),
    autosaveGet: vi.fn(async (path: string) => ok(records.get(path) ?? null)),
    autosaveDelete: vi.fn(async (path: string) => {
      records.delete(path);
      return ok(null);
    }),
  } as Pick<SaveCommands, "autosavePut" | "autosaveGet" | "autosaveDelete">;
}

/** The words that OCR "reads" on a page (from 0). */
export const ocrWords = (page: number) => `ocr page ${page + 1}`;

/** The answer of Rust after a run that read `pages`. */
export function ocrResult(output: string, pages: readonly number[], skipped: number): OcrResult {
  return {
    output_paths: [output],
    pages_processed: pages.length,
    skipped_pages: skipped,
    characters_recognized: pages.length * 8,
    average_confidence: 95,
    page_confidences: [],
    low_confidence_pages: [],
    cache_hits: 0,
    engine: "tesseract",
    backend_notice: null,
  };
}

interface FakePage {
  kind: PageKind;
  text: string;
  pictures: number;
}

const fakePage = (kind: PageKind): FakePage =>
  kind === "text" ? { kind, text: TYPED, pictures: 0 } : { kind, text: "", pictures: 1 };

interface FakeFile {
  pages: FakePage[];
  /** The annotations by object number. */
  items: Map<number, string>;
  field: string | null | undefined;
  modified: number;
  /** Every write of the app gives new bytes, so a right signature breaks. */
  signature?: "right" | "broken";
}

const FIELD_ID = "5:0";

export class FakeDisk implements SaveDisk {
  readonly files = new Map<string, FakeFile>();
  readonly records = new Map<string, string>();
  private readonly pictures = new Set<string>();
  private time = 1_000;
  private serial = 0;

  readonly commands: SaveCommands = {
    ...recordCommands(this.records),
    applyAnnotationsCmd: vi.fn(async ({ input, output, annotations, replaced }) => {
      const items = new Map(this.read(input).items);
      for (const { object } of replaced) {
        if (!items.delete(object)) return failure("invalid_argument", `no object ${object}`);
      }
      const refs = annotations.map((annotation) => {
        const object = Math.max(9, ...items.keys()) + 1;
        items.set(object, textOf(annotation));
        return { object, generation: 0 };
      });
      this.writeNew(output, { ...this.read(input), items });
      return ok(refs);
    }),
    readFormFieldsCmd: vi.fn(async (path) => {
      const file = this.files.get(path);
      if (!file) return failure("file_not_found", path);
      return ok(file.field === undefined ? [] : [fakeField(file.field)]);
    }),
    setFormValuesCmd: vi.fn(async ({ input, output, updates }) => {
      this.writeNew(output, { ...this.read(input), field: updates[0].value });
      return ok(null);
    }),
    workFilePath: vi.fn(async (label) => ok(`W:\\work\\${label}-${++this.serial}.pdf`)),
    deleteWorkFiles: vi.fn(async (paths) => {
      for (const path of paths) this.files.delete(path);
      return ok(null);
    }),
    saveDocument: vi.fn(async (source, target, expected) => {
      if (expected && !sameTime(expected, this.files.get(target))) {
        return failure("io_error", "target_changed");
      }
      if (this.isKept(target, expected)) return failure("io_error", "signed_file_kept");
      this.write(target, this.read(source));
      return ok(this.stamp(target));
    }),
    makeBaseCopy: vi.fn(async (source) => {
      const file = this.files.get(source);
      if (!file) return failure("file_not_found", source);
      const path = `W:\\base-copies\\base-${++this.serial}.pdf`;
      const source_stamp = this.stamp(source);
      this.write(path, file);
      return ok({ path, stamp: this.stamp(path), source_stamp });
    }),
    deleteBaseCopy: vi.fn(async (path) => {
      this.files.delete(path);
      return ok(null);
    }),
    fileStamp: vi.fn(async (path) =>
      this.files.has(path) ? ok(this.stamp(path)) : failure("file_not_found", path),
    ),
    signatureState: vi.fn(async (path) => {
      const { signature } = this.read(path);
      if (signature === undefined) return ok(null);
      return ok(signature === "right" ? "unchanged" : "changed");
    }),
    signedFileIsKept: vi.fn(async (path, lastSave) => ok(this.isKept(path, lastSave))),
    ocrPdfCmd: vi.fn(async ({ input, output, options }, channel) => {
      const file = this.read(input);
      const targets = pagesToRead(file.pages, options.pages ?? "all");
      if (targets.length === 0) return failure("ocr_no_image_page", "");
      const pages = file.pages.map((page, index) =>
        targets.includes(index) ? { ...page, text: ocrWords(index) } : page,
      );
      channel.onmessage({ done: targets.length, total: targets.length });
      this.writeNew(output, { ...file, pages });
      return ok(ocrResult(output, targets, pages.length - targets.length));
    }),
    cancelJob: vi.fn(async () => ok(null)),
    stampPagesCmd: vi.fn(async ({ input, output, picture, pages }) => {
      if (!this.pictures.has(picture)) return failure("picture_missing", "");
      const file = this.read(input);
      const stamped = file.pages.map((page, index) =>
        pages === null || pages.includes(index + 1)
          ? { ...page, pictures: page.pictures + 1 }
          : page,
      );
      this.writeNew(output, { ...file, pages: stamped });
      return ok(null);
    }),
  };

  async addPdf(name: string, withField = false): Promise<string> {
    return this.addScan(name, ["text"], withField);
  }

  async addScan(name: string, kinds: readonly PageKind[], withField = false): Promise<string> {
    const path = this.pathOf(name);
    const field = withField ? null : undefined;
    const pages = kinds.map(fakePage);
    this.write(path, { pages, items: new Map(), field, modified: 0 });
    return path;
  }

  async addSigned(name: string): Promise<string> {
    const path = await this.addPdf(name);
    this.files.get(path)!.signature = "right";
    return path;
  }

  snapshot(path: string): string {
    const file = this.read(path);
    return JSON.stringify({ ...file, items: [...file.items] });
  }

  async addPicture(name: string): Promise<string> {
    const path = this.pathOf(name);
    this.pictures.add(path);
    return path;
  }

  pathOf(name: string): string {
    return `A:\\docs\\${name}`;
  }

  async contents(path: string): Promise<string[]> {
    return [...this.read(path).items.values()];
  }

  async pageTexts(path: string): Promise<string[]> {
    return this.read(path).pages.map((page) => page.text);
  }

  async pagePictures(path: string): Promise<number[]> {
    return this.read(path).pages.map((page) => page.pictures);
  }

  workFiles(): string[] {
    return [...this.files.keys()].filter((path) => path.startsWith("W:\\work\\"));
  }

  async field(path: string) {
    return { id: FIELD_ID, value: this.read(path).field ?? null };
  }

  async changeOutside(path: string): Promise<void> {
    this.write(path, this.read(path));
  }

  async remove(path: string): Promise<void> {
    this.files.delete(path);
  }

  exists(path: string): boolean {
    return this.files.has(path);
  }

  baseCopies(): string[] {
    return [...this.files.keys()].filter((path) => path.startsWith("W:\\base-copies\\"));
  }

  private read(path: string): FakeFile {
    const file = this.files.get(path);
    if (!file) throw new Error(`no file ${path}`);
    return file;
  }

  /** The rule of `is_kept` in Rust. */
  private isKept(path: string, lastSave: FileStamp | null): boolean {
    const file = this.files.get(path);
    if (file?.signature !== "broken") return file?.signature === "right";
    return lastSave === null || !sameTime(lastSave, file);
  }

  private writeNew(path: string, file: FakeFile): void {
    this.write(path, { ...file, signature: file.signature && "broken" });
  }

  private write(path: string, file: FakeFile): void {
    this.time += 1;
    this.files.set(path, { ...file, items: new Map(file.items), modified: this.time });
  }

  private stamp(path: string): FileStamp {
    return { size_bytes: 100, modified_ms: this.read(path).modified };
  }
}

function pagesToRead(pages: readonly FakePage[], choice: OcrPages): number[] {
  if (typeof choice === "object") return [choice.page];
  return pages.flatMap((page, index) => (page.text === "" ? [index] : []));
}

function sameTime(expected: FileStamp, file: FakeFile | undefined): boolean {
  return expected.modified_ms === file?.modified;
}

function textOf(annotation: Annotation): string {
  return "contents" in annotation && annotation.contents ? annotation.contents : annotation.type;
}

function fakeField(value: string | null) {
  return {
    id: FIELD_ID,
    name: "Name",
    kind: "text" as const,
    value,
    page_index: 0,
    rect: [100, 600, 240, 622],
    boxes: [{ page_index: 0, rect: [100, 600, 240, 622] }],
    options: [],
    multiline: false,
    signature: null,
    read_only: false,
  } as never;
}
