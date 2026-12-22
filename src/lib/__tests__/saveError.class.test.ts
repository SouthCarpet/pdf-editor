// Plan 177 A1, fix round 2, finding 3: the class test of the front end.
//
// Class: every place of the app code that turns the error of a command into
// text for the user. Such a place uses a function of `lib/saveError.ts`, so
// a lock, a full disk or a refused access shows its translated cause. This
// test scans the source for the two forms that skip those functions:
//   1. `JSON.stringify(error)`: the raw `{ key, data }` value as text.
//   2. "errors:${key}": a direct translation of the key, which shows
//      "I/O error: file_locked" for a named cause.
//
// The scan is a text match. Known false positives: a match in a comment or
// in a string, and a `JSON.stringify` of a value that is no command error.
// Such a line gets an entry in ALLOWED with its reason; code is never
// removed to pass. The scan does not see an error with another name than
// `error`, `err` or `e`.
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";

const SOURCE_ROOT = join(process.cwd(), "src");

const RAW_ERROR_VALUE = /JSON\.stringify\(\s*(?:[\w$]+\.)*(?:error|err|e)\s*\)/;
const DIRECT_KEY_TEXT = /errors:\$\{/;

/** The one file that may translate an error key: the functions themselves. */
const HELPER_FILE = "lib/saveError.ts";

/** The lines that may hold a form, as "file: text of the line", with the reason. */
const ALLOWED: Record<string, string> = {
  'components/workspace/WorkspaceRoute.tsx: err instanceof Error ? err.message : typeof err === "string" ? err : JSON.stringify(err);':
    "the value is no command error: `isAppError(err)` takes that case in the line before",
};

function isAppCode(name: string): boolean {
  return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) && !name.endsWith(".d.ts");
}

function appFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      return entry.name === "__tests__" || entry.name === "test" ? [] : appFiles(path);
    }
    return isAppCode(entry.name) ? [path] : [];
  });
}

/** Each line of `source` that holds a form, as "file: text of the line". */
function rawErrorLines(file: string, source: string): string[] {
  return source
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => !line.startsWith("//") && !line.startsWith("*"))
    .filter(
      (line) => RAW_ERROR_VALUE.test(line) || (file !== HELPER_FILE && DIRECT_KEY_TEXT.test(line)),
    )
    .map((line) => `${file}: ${line}`);
}

function allRawErrorLines(): string[] {
  return appFiles(SOURCE_ROOT).flatMap((path) =>
    rawErrorLines(relative(SOURCE_ROOT, path).replaceAll("\\", "/"), readFileSync(path, "utf8")),
  );
}

describe("front-end error text class (fix round 2, finding 3)", () => {
  it("has no app code that shows the raw value or the raw key of a command error", () => {
    const unexpected = allRawErrorLines().filter((line) => !(line in ALLOWED));

    expect(unexpected, "use commandErrorText, commandErrorDetail or keyedErrorText").toEqual([]);
  });

  it("has a line and a reason for every allow entry", () => {
    const found = allRawErrorLines();

    expect(Object.keys(ALLOWED).filter((line) => !found.includes(line))).toEqual([]);
    expect(Object.values(ALLOWED).filter((reason) => reason.trim() === "")).toEqual([]);
  });

  it("finds each form and skips comments and other values", () => {
    const source = [
      "setError(JSON.stringify(result.error));",
      "return JSON.stringify(error);",
      "const raw = JSON.stringify(err);",
      "setError(JSON.stringify(e));",
      "const text = t(`errors:${error.key}`, data);",
      "// setError(JSON.stringify(error));",
      "const body = JSON.stringify(payload);",
      "const graph = JSON.stringify(state.graph);",
    ].join("\n");

    expect(rawErrorLines("components/Panel.tsx", source)).toEqual([
      "components/Panel.tsx: setError(JSON.stringify(result.error));",
      "components/Panel.tsx: return JSON.stringify(error);",
      "components/Panel.tsx: const raw = JSON.stringify(err);",
      "components/Panel.tsx: setError(JSON.stringify(e));",
      "components/Panel.tsx: const text = t(`errors:${error.key}`, data);",
    ]);
  });

  it("lets the helper file translate an error key", () => {
    const source = "return i18n.t(`errors:${error.key}`, data);";

    expect(rawErrorLines(HELPER_FILE, source)).toEqual([]);
  });
});
