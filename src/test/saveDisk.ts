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
import type { Annotation, commands, FileStamp } from "@/bindings";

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
  | "isSigned"
  | "autosavePut"
  | "autosaveGet"
  | "autosaveDelete";

export type SaveCommands = { [Name in SaveCommand]: Mock<Commands[Name]> };

export interface SaveDisk {
  commands: SaveCommands;
  /** A user file with one page, an optional text field "Name" and no
   * annotation. Gives its path. */
  addPdf: (name: string, withField?: boolean) => Promise<string>;
  /** A path in the folder of the user, for a file that a save makes. */
  pathOf: (name: string) => string;
  /** The text of each annotation in the file. */
  contents: (path: string) => Promise<string[]>;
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

interface FakeFile {
  /** The annotations by object number. */
  items: Map<number, string>;
  field: string | null | undefined;
  modified: number;
  signed: boolean;
}

const FIELD_ID = "5:0";

export class FakeDisk implements SaveDisk {
  readonly files = new Map<string, FakeFile>();
  readonly records = new Map<string, string>();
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
      this.write(output, { ...this.read(input), items });
      return ok(refs);
    }),
    readFormFieldsCmd: vi.fn(async (path) => {
      const file = this.files.get(path);
      if (!file) return failure("file_not_found", path);
      return ok(file.field === undefined ? [] : [fakeField(file.field)]);
    }),
    setFormValuesCmd: vi.fn(async ({ input, output, updates }) => {
      this.write(output, { ...this.read(input), field: updates[0].value });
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
    isSigned: vi.fn(async (path) => ok(this.read(path).signed)),
  };

  async addPdf(name: string, withField = false): Promise<string> {
    const path = this.pathOf(name);
    const field = withField ? null : undefined;
    this.write(path, { items: new Map(), field, modified: 0, signed: false });
    return path;
  }

  pathOf(name: string): string {
    return `A:\\docs\\${name}`;
  }

  async contents(path: string): Promise<string[]> {
    return [...this.read(path).items.values()];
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

  /** The base copies that are on the disk now. */
  baseCopies(): string[] {
    return [...this.files.keys()].filter((path) => path.startsWith("W:\\base-copies\\"));
  }

  private read(path: string): FakeFile {
    const file = this.files.get(path);
    if (!file) throw new Error(`no file ${path}`);
    return file;
  }

  private write(path: string, file: FakeFile): void {
    this.time += 1;
    this.files.set(path, { ...file, items: new Map(file.items), modified: this.time });
  }

  private stamp(path: string): FileStamp {
    return { size_bytes: 100, modified_ms: this.read(path).modified };
  }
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
    read_only: false,
  } as never;
}
