// Plan 177 A6, controller calls 12 and 13: how a row of a file names it.
import { describe, expect, it } from "vitest";
import { fileName, shortFolders, splitName } from "../filePath";

describe("fileName", () => {
  it.each([
    ["C:\\Zmluvy\\Nájomná zmluva č. 1.pdf", "Nájomná zmluva č. 1.pdf"],
    ["C:/docs/100% done.pdf", "100% done.pdf"],
    ["\\\\server\\share\\a.pdf", "a.pdf"],
    ["a.pdf", "a.pdf"],
  ])("of %s is %s", (path, name) => {
    expect(fileName(path)).toBe(name);
  });
});

describe("splitName", () => {
  it("keeps the last letters and the extension of a long name together", () => {
    const [start, end] = splitName(`${"a".repeat(190)}-final.pdf`);
    expect(end).toBe("-final.pdf");
    expect(start).toBe("a".repeat(190));
  });

  it("does not cut a short name", () => {
    expect(splitName("Contract.pdf")).toEqual(["Contract.pdf", ""]);
  });

  it("does not cut a letter from its accent", () => {
    // "č" as "c" and a loose accent, as macOS writes it.
    const loose = "c\u030c";
    const [start, end] = splitName(`${"a".repeat(40)}${loose.repeat(9)}.pdf`);
    expect(start.endsWith("\u030c")).toBe(true);
    expect(end.startsWith(loose)).toBe(true);
  });

  it("takes a very long extension as a part of the name", () => {
    const [, end] = splitName(`${"a".repeat(40)}.${"b".repeat(40)}`);
    expect(end).toBe("b".repeat(10));
  });
});

describe("shortFolders", () => {
  it("names the last two folders", () => {
    expect(shortFolders(["C:\\Users\\Eva\\Documents\\Zmluvy\\a.pdf"])).toEqual(["…\\Documents\\Zmluvy"]);
  });

  it.each([
    ["C:\\a.pdf", "C:\\"],
    ["C:/docs/a.pdf", "C:\\docs"],
    ["\\\\server\\share\\a.pdf", "\\\\server\\share"],
    ["a.pdf", ""],
  ])("names a short path in full: %s", (path, folder) => {
    expect(shortFolders([path])).toEqual([folder]);
  });

  it("tells two files with one name apart, also when the last folders are equal", () => {
    expect(
      shortFolders([
        "C:\\Praca\\2025\\Zmluvy\\Januar\\a.pdf",
        "C:\\Praca\\2026\\Zmluvy\\Januar\\A.PDF",
        "C:\\Praca\\2026\\Zmluvy\\Januar\\b.pdf",
      ]),
    ).toEqual(["…\\2025\\Zmluvy\\Januar", "…\\2026\\Zmluvy\\Januar", "…\\Zmluvy\\Januar"]);
  });

  it("gives one file twice in a list the same folder", () => {
    const path = "C:\\Users\\Eva\\Documents\\Zmluvy\\a.pdf";
    expect(shortFolders([path, path])).toEqual(["…\\Documents\\Zmluvy", "…\\Documents\\Zmluvy"]);
  });
});
