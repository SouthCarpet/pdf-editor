import { describe, expect, it } from "vitest";
import { filterPdfPaths, moveItem } from "../fileOpening";

describe("file opening helpers", () => {
  it("keeps PDF paths and ignores other file types while preserving input order", () => {
    expect(
      filterPdfPaths([
        "C:\\Docs\\First.PDF",
        "C:\\Docs\\notes.txt",
        "C:\\Docs\\Second.pdf",
      ])
    ).toEqual(["C:\\Docs\\First.PDF", "C:\\Docs\\Second.pdf"]);
  });

  it("moves an item without mutating the source list", () => {
    const source = ["a.pdf", "b.pdf", "c.pdf"];
    expect(moveItem(source, 2, 0)).toEqual(["c.pdf", "a.pdf", "b.pdf"]);
    expect(source).toEqual(["a.pdf", "b.pdf", "c.pdf"]);
  });
});
