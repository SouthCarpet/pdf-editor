// The save flow on real PDF files, through the Rust write path of the app.
// `src-tauri/examples/save_steps.rs` answers the commands; `cargo test`
// builds it. Where it is not built (a CI job without Rust), the tests skip,
// unless PDF_EDITOR_REQUIRE_SAVE_STEPS says that it must be there.
import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { vi } from "vitest";
import type { FormField } from "@/bindings";
import { ok, recordCommands, type SaveCommands, type SaveDisk } from "./saveDisk";

const PROGRAM = resolve("src-tauri/target/debug/examples/save_steps.exe");
const SAMPLE = resolve("src-tauri/tests/fixtures/pdfs/sample.pdf");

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
    isSigned: vi.fn((path) => this.call("isSigned", path)),
  };

  async addPdf(name: string, withField = false): Promise<string> {
    const path = this.pathOf(name);
    if (!withField) {
      copyFileSync(SAMPLE, path);
      return path;
    }
    const field = {
      type: "form_field",
      page: 0,
      rect: [100, 600, 240, 622],
      name: "Name",
      kind: "text",
      multiline: false,
      font_size: 12,
    };
    const args = { input: SAMPLE, output: path, annotations: [field], replaced: [], job_id: "" };
    await this.value("applyAnnotations", args);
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
