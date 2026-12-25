// Plan 177 A4, controller call 14: the last used language, then the language
// of the interface, then English, then the first one. Each only when it is
// installed.
import { expect, it } from "vitest";
import { firstOcrLanguages, ocrLanguageName } from "../ocrLanguages";

it("first_ocr_language_follows_the_order", () => {
  const all = ["ces", "eng", "slk"];
  expect(firstOcrLanguages(all, "ces", "sk")).toEqual(["ces"]);
  expect(firstOcrLanguages(all, "slk+eng", "en-GB")).toEqual(["slk", "eng"]);
  expect(firstOcrLanguages(all, null, "sk")).toEqual(["slk"]);
  expect(firstOcrLanguages(["ces", "eng"], null, "sk")).toEqual(["eng"]);
  expect(firstOcrLanguages(["ces", "fra"], null, "sk")).toEqual(["ces"]);
  expect(firstOcrLanguages([], "ces", "sk")).toEqual([]);
});

it("a last used language that is gone does not count, also as one of two", () => {
  expect(firstOcrLanguages(["eng", "slk"], "deu", "sk")).toEqual(["slk"]);
  expect(firstOcrLanguages(["eng", "slk"], "slk+deu", "en-GB")).toEqual(["eng"]);
});

it("gives a language its name, and a code that has none stays", () => {
  expect(ocrLanguageName("slk", "sk")).toBe("slovenčina");
  expect(ocrLanguageName("slk", "en-GB")).toBe("Slovak");
  expect(ocrLanguageName("chi_sim", "en-GB")).toBe("chi_sim");
});
