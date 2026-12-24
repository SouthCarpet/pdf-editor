// The five fonts at the top of the font list (plan 177 A4, controller call 6).
// The expected orders come from the plan: the most used first, then the basic
// fonts in the order of the specification.
import { beforeEach, describe, expect, it } from "vitest";
import { countFontUse, readFontUses, topFonts } from "../fontUses";

const INSTALLED = ["Arial", "Bahnschrift", "Calibri", "Consolas", "Courier New", "Georgia", "Impact", "Segoe UI", "Tahoma", "Times New Roman", "Verdana"];

beforeEach(() => localStorage.clear());

describe("topFonts", () => {
  it("font_top_group_first_start_exact", () => {
    expect(topFonts(INSTALLED, {})).toEqual(["Arial", "Times New Roman", "Calibri", "Segoe UI", "Courier New"]);
  });

  it("skips a basic font that is not installed", () => {
    const withoutCalibri = INSTALLED.filter((family) => family !== "Calibri");
    expect(topFonts(withoutCalibri, {})).toEqual(["Arial", "Times New Roman", "Segoe UI", "Courier New"]);
  });

  it("font_top_group_uses_counts", () => {
    expect(topFonts(INSTALLED, { Verdana: 2, Georgia: 7, Arial: 1 })).toEqual([
      "Georgia",
      "Verdana",
      "Arial",
      "Times New Roman",
      "Calibri",
    ]);
  });

  it("holds the five most used fonts when more fonts were used", () => {
    const uses = { Bahnschrift: 1, Consolas: 6, Georgia: 5, Impact: 4, Tahoma: 3, Verdana: 2 };
    expect(topFonts(INSTALLED, uses)).toEqual(["Consolas", "Georgia", "Impact", "Tahoma", "Verdana"]);
  });

  it("leaves out a used font that is gone and fills its place with a basic font", () => {
    expect(topFonts(INSTALLED, { "Removed Sans": 9, Georgia: 1 })).toEqual([
      "Georgia",
      "Arial",
      "Times New Roman",
      "Calibri",
      "Segoe UI",
    ]);
  });
});

describe("stored font uses", () => {
  it("counts each choice and keeps the count for the next start", () => {
    countFontUse("Georgia");
    countFontUse("Georgia");
    countFontUse("Verdana");
    expect(readFontUses()).toEqual({ Georgia: 2, Verdana: 1 });
  });

  it.each([
    ["no JSON", "{Georgia"],
    ["a list", '["Georgia"]'],
    ["null", "null"],
    ["counts that are no positive numbers", '{"Georgia":"7","Arial":-1,"Verdana":null,"Impact":0}'],
  ])("reads broken content as no uses: %s", (_name, stored) => {
    localStorage.setItem("pdf-editor.fontUses", stored);
    expect(readFontUses()).toEqual({});
  });

  it("keeps the good counts of a store with one broken count", () => {
    localStorage.setItem("pdf-editor.fontUses", '{"Georgia":3,"Arial":"x"}');
    expect(readFontUses()).toEqual({ Georgia: 3 });
  });

  it("removes the list of recent fonts of version 1.1", () => {
    localStorage.setItem("pdf-editor.recentFonts", '["Georgia"]');
    countFontUse("Arial");
    expect(localStorage.getItem("pdf-editor.recentFonts")).toBeNull();
  });
});
