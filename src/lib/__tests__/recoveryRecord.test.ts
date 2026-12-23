// Plan 177 A3 P4: a recovery record names the files that its items belong
// to. A restore never puts an item onto a file that can hold it already, and
// a broken field never hides the items. Oracle: the P4 section of the plan
// and "States and damaged input" of the brief of P4.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { FileStamp } from "@/bindings";

const fileStamp = vi.hoisted(() => vi.fn());
vi.mock("@/bindings", () => ({ commands: { fileStamp } }));

import { parseAutosaveRecord, restorePlan } from "../recoveryRecord";

const SAVED = "A:\\docs\\saved.pdf";
const BASE = "W:\\base-copies\\base-1.pdf";
const STAMP: FileStamp = { size_bytes: 100, modified_ms: 1_000 };
const BASE_STAMP: FileStamp = { size_bytes: 90, modified_ms: 900 };
const OTHER_STAMP: FileStamp = { size_bytes: 100, modified_ms: 2_000 };

/** The stamp of each file that is on the disk. */
let disk: Record<string, FileStamp>;

function record(files: object, item: object = {}) {
  const parsed = parseAutosaveRecord(
    JSON.stringify({
      v: 1,
      savedAt: 1,
      annotations: [{ type: "note", __clientId: "one", ...item }],
      filledMarks: { key: "", ids: [], fieldIdByClientId: {} },
      ...files,
    }),
  );
  if (parsed === null) throw new Error("the record was refused");
  return parsed;
}

const replacing = { __replaces: { object: 7, generation: 0 } };
const withBase = (savedAt: number | null) => ({
  basePath: BASE,
  baseStamp: BASE_STAMP,
  written: null,
  savedAt,
});

beforeEach(() => {
  disk = { [SAVED]: STAMP, [BASE]: BASE_STAMP };
  fileStamp.mockImplementation(async (path: string) =>
    path in disk
      ? { status: "ok", data: disk[path] }
      : { status: "error", error: { key: "file_not_found", data: null } },
  );
});

describe("restorePlan", () => {
  it("an old record without the new fields goes onto the opened file, as before", async () => {
    expect(await restorePlan(record({}, replacing))).toEqual({ kind: "original" });
  });

  it("a record of a saved file goes onto that file when it is the same", async () => {
    expect(await restorePlan(record({ savedPath: SAVED, stamp: STAMP }, replacing))).toEqual({
      kind: "files",
      saved: { path: SAVED, stamp: STAMP },
    });
  });

  it("a record with a base copy goes onto the copy and names the saved file", async () => {
    const files = { savedPath: SAVED, stamp: STAMP, basePath: BASE, timedAt: 5 };
    expect(await restorePlan(record(files))).toEqual({
      kind: "files",
      saved: { path: SAVED, stamp: STAMP },
      timedSave: withBase(5),
    });
  });

  it.each([
    ["changed", () => (disk[SAVED] = OTHER_STAMP)],
    ["is gone", () => delete disk[SAVED]],
  ])("the base copy alone is used when the saved file %s", async (_name, change) => {
    change();
    const files = { savedPath: SAVED, stamp: STAMP, basePath: BASE, timedAt: 5 };
    expect(await restorePlan(record(files, replacing))).toEqual({
      kind: "files",
      saved: undefined,
      timedSave: withBase(null),
    });
  });

  it("nothing is restored when the base copy is gone: the saved file can hold the items", async () => {
    delete disk[BASE];
    const files = { savedPath: SAVED, stamp: STAMP, basePath: BASE };
    expect(await restorePlan(record(files))).toEqual({ kind: "blocked" });
  });

  it("an edit of a saved item is not restored onto another file", async () => {
    disk[SAVED] = OTHER_STAMP;
    const files = { savedPath: SAVED, stamp: STAMP };
    expect(await restorePlan(record(files, replacing))).toEqual({ kind: "blocked" });
    expect(await restorePlan(record(files))).toEqual({ kind: "original" });
  });

  describe("a record with broken new fields", () => {
    it.each([{ savedPath: 7 }, { savedPath: "" }, { savedPath: SAVED, stamp: "x" }])(
      "keeps new items: %j",
      async (files) => {
        expect(await restorePlan(record(files))).toEqual({ kind: "original" });
        expect(await restorePlan(record(files, replacing))).toEqual({ kind: "blocked" });
      },
    );

    it("a broken base copy path says that a timed save ran, so nothing is safe", async () => {
      const files = { savedPath: SAVED, stamp: STAMP, basePath: 7 };
      expect(await restorePlan(record(files))).toEqual({ kind: "blocked" });
    });

    it("a broken stamp still restores onto the base copy", async () => {
      const files = { savedPath: SAVED, stamp: { size_bytes: "x" }, basePath: BASE, timedAt: "x" };
      expect(await restorePlan(record(files))).toEqual({
        kind: "files",
        saved: undefined,
        timedSave: withBase(null),
      });
    });
  });
});
