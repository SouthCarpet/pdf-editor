import { describe, expect, it } from "vitest";
import {
  standardFontPostScriptName,
  previewFontFamily,
  type StandardTextFamily,
} from "../standardTextStyle";

describe("standardFontPostScriptName", () => {
  it.each<[StandardTextFamily, boolean, boolean, string]>([
    ["Helvetica", false, false, "Helvetica"],
    ["Helvetica", true, false, "Helvetica-Bold"],
    ["Helvetica", false, true, "Helvetica-Oblique"],
    ["Helvetica", true, true, "Helvetica-BoldOblique"],
    ["Times", false, false, "Times-Roman"],
    ["Times", true, false, "Times-Bold"],
    ["Times", false, true, "Times-Italic"],
    ["Times", true, true, "Times-BoldItalic"],
    ["Courier", false, false, "Courier"],
    ["Courier", true, false, "Courier-Bold"],
    ["Courier", false, true, "Courier-Oblique"],
    ["Courier", true, true, "Courier-BoldOblique"],
  ])("maps %s bold=%s italic=%s to %s", (family, bold, italic, expected) => {
    expect(standardFontPostScriptName(family, bold, italic)).toBe(expected);
  });
});

describe("previewFontFamily", () => {
  it("uses the Helvetica sans-serif stack", () => {
    expect(previewFontFamily("Helvetica")).toBe(
      '"Helvetica Neue", Helvetica, Arial, sans-serif'
    );
  });

  it("uses the Times serif stack", () => {
    expect(previewFontFamily("Times")).toBe('"Times New Roman", Times, serif');
  });

  it("uses the Courier monospace stack", () => {
    expect(previewFontFamily("Courier")).toBe('"Courier New", Courier, monospace');
  });

  it("uses the installed font itself for every other family", () => {
    expect(previewFontFamily("Segoe UI")).toBe('"Segoe UI", sans-serif');
  });

  it("escapes a name with a quote", () => {
    expect(previewFontFamily('My "Best" Font')).toBe('"My \\"Best\\" Font", sans-serif');
  });
});
