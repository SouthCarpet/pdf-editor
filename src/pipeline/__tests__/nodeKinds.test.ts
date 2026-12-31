import { describe, expect, it } from "vitest";
import i18n from "@/i18n";
import { NODE_KINDS, nodeKindByKey, payloadToRust, type NodeKindPayload } from "../nodeKinds";

describe("Open file pipeline node", () => {
  it("is registered as the first input step", () => {
    const openFile = nodeKindByKey("open_file");

    expect(openFile.category).toBe("input");
    expect(NODE_KINDS.findIndex((node) => node.key === "open_file")).toBe(0);
    expect(openFile.defaultPayload()).toEqual({
      kind: "open_file",
      paths: [],
    });
  });

  it("serializes selected paths for the Rust DAG", () => {
    expect(
      payloadToRust({
        kind: "open_file",
        paths: ["C:\\docs\\one.pdf", "C:\\docs\\two.pdf"],
      }),
    ).toEqual({
      type: "open_file",
      paths: ["C:\\docs\\one.pdf", "C:\\docs\\two.pdf"],
    });
  });
});

/** The app gives a list of values for these fields, so no user empties them. */
const CHOICES = ["kind", "preset", "format", "output"];

/** `value` with each list and each text in it empty. The kind of the step stays. */
function emptied(value: unknown): unknown {
  if (Array.isArray(value)) return [];
  if (typeof value === "string") return "";
  if (value === null || typeof value !== "object") return value;
  const fields = Object.entries(value).map(([name, field]) => {
    return [name, CHOICES.includes(name) ? field : emptied(field)];
  });
  return Object.fromEntries(fields);
}

/** Brackets with nothing in them, or a sign at an end where a value is missing. */
const WITH_A_GAP = /\[\s*\]|\(\s*\)|[:,/@]\s*$|^\s*[:,/@]/;

describe.each(["en-GB", "sk"])("the line under a step with nothing in its fields (%s)", (language) => {
  it.each(NODE_KINDS.map((step) => step.key))("%s has no gap", async (key) => {
    await i18n.changeLanguage(language);
    const step = nodeKindByKey(key);

    const line = step.summary(emptied(step.defaultPayload()) as NodeKindPayload, i18n.t);

    expect(line).not.toMatch(WITH_A_GAP);
  });
});

describe("the line under a Save step", () => {
  it("is only the folder when the name is empty", () => {
    const line = nodeKindByKey("save").summary({ kind: "save", dir: "C:\\out", name_template: "" }, i18n.t);
    expect(line).toBe("C:\\out");
  });
});

describe("the line under a step that waits for its pages", () => {
  it.each([
    ["en-GB", "0 pages"],
    ["sk", "0 strán"],
  ])("says that it has none (%s)", async (language, line) => {
    await i18n.changeLanguage(language);
    for (const key of ["organize_reorder", "extract", "organize_delete"] as const) {
      const step = nodeKindByKey(key);
      expect(step.summary(emptied(step.defaultPayload()) as NodeKindPayload, i18n.t), key).toBe(line);
    }
  });

  it("names them when there are some", async () => {
    await i18n.changeLanguage("en-GB");
    const reorder = nodeKindByKey("organize_reorder").summary({ kind: "organize_reorder", new_order: [3, 1, 2] }, i18n.t);
    const extract = nodeKindByKey("extract").summary({ kind: "extract", options: { pageInput: "1-3, 5" } }, i18n.t);
    expect([reorder, extract]).toEqual(["order [3, 1, 2]", "pages: 1-3, 5"]);
  });
});
