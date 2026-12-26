// The installed fonts in the UI (plan 177 A4, step 5): what the list holds
// while it loads and after a failure, and which face a family gives.
// `listFontsCmd` is a stub of the Tauri command.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SystemFont } from "@/bindings";

const { listFontsCmd } = vi.hoisted(() => ({ listFontsCmd: vi.fn() }));
vi.mock("@/bindings", () => ({ commands: { listFontsCmd } }));

import { familiesOf, findFace, resolveFace, STANDARD_FACES, useFontList } from "../fontList";
import { systemFont } from "@/test/systemFont";

const answer = (fonts: SystemFont[], hidden = 0) => ({
  status: "ok" as const,
  data: { fonts, hidden_families: hidden },
});

const ARIAL = [
  systemFont("Arial", { postscript_name: "ArialMT" }),
  systemFont("Arial", { postscript_name: "Arial-BoldMT", weight: 700 }),
  systemFont("Arial", { postscript_name: "Arial-Black", weight: 900 }),
  systemFont("Arial", { postscript_name: "Arial-ItalicMT", italic: true }),
];

beforeEach(() => {
  useFontList.setState(useFontList.getInitialState(), true);
  listFontsCmd.mockReset().mockResolvedValue(answer(ARIAL, 14));
});

describe("useFontList", () => {
  it("has the three standard families before the list is there", () => {
    expect(useFontList.getState().state).toBe("loading");
    expect(familiesOf(useFontList.getState().fonts).map((f) => f.family)).toEqual(["Courier", "Helvetica", "Times"]);
  });

  it("holds the installed fonts and the number of hidden families after the load", async () => {
    await useFontList.getState().load();
    expect(useFontList.getState()).toMatchObject({ state: "ready", hiddenFamilies: 14 });
    expect(useFontList.getState().fonts).toContainEqual(ARIAL[0]);
  });

  it.each([
    ["the command gives an error", () => listFontsCmd.mockResolvedValue({ status: "error", error: {} })],
    ["the command throws", () => listFontsCmd.mockRejectedValue(new Error("no backend"))],
    ["no installed font can be read", () => listFontsCmd.mockResolvedValue(answer([...STANDARD_FACES]))],
  ])("keeps the standard families and says so when %s", async (_name, breakIt) => {
    breakIt();
    await useFontList.getState().load();
    expect(useFontList.getState().state).toBe("failed");
    expect(resolveFace(useFontList.getState().fonts, "Times", true, false)?.postscript_name).toBe("Times-Bold");
  });

  it("loads the list when the next try works", async () => {
    listFontsCmd.mockRejectedValueOnce(new Error("no backend"));
    await useFontList.getState().load();
    await useFontList.getState().load();
    expect(useFontList.getState().state).toBe("ready");
  });

  it("keeps a good list when a later read fails", async () => {
    await useFontList.getState().load();
    listFontsCmd.mockRejectedValueOnce(new Error("no backend"));
    await useFontList.getState().load();
    expect(useFontList.getState().state).toBe("ready");
    expect(useFontList.getState().fonts).toContainEqual(ARIAL[0]);
  });
});

describe("familiesOf", () => {
  it("gives each family once in the order of the alphabet, without the two symbol fonts of PDF", () => {
    const fonts = [
      systemFont("Zeta"),
      ...ARIAL,
      systemFont("Symbol", { is_standard_14: true, names_itself: false }),
      systemFont("ZapfDingbats", { is_standard_14: true, names_itself: false }),
      systemFont("Wingdings", { names_itself: false }),
    ];
    expect(familiesOf(fonts)).toEqual([
      { family: "Arial", namesItself: true },
      { family: "Wingdings", namesItself: false },
      { family: "Zeta", namesItself: true },
    ]);
  });

  it("sorts Chiller under C on a Slovak PC", () => {
    const slovak = new Intl.Collator("sk").compare;
    vi.spyOn(String.prototype, "localeCompare").mockImplementation(function (this: string, other) {
      return slovak(String(this), other);
    });
    const fonts = ["Harrington", "Chiller", "Calibri", "David"].map((family) => systemFont(family));
    expect(familiesOf(fonts).map((f) => f.family)).toEqual(["Calibri", "Chiller", "David", "Harrington"]);
    vi.restoreAllMocks();
  });
});

describe("the face of a family", () => {
  it("is the nearest to regular or bold, not the heaviest", () => {
    expect(findFace(ARIAL, "Arial", false, false)?.postscript_name).toBe("ArialMT");
    expect(findFace(ARIAL, "Arial", true, false)?.postscript_name).toBe("Arial-BoldMT");
  });

  it("is the first of two equal faces, which has the normal width", () => {
    const fonts = [systemFont("Arial", { postscript_name: "ArialMT" }), systemFont("Arial", { postscript_name: "ArialNarrow" })];
    expect(findFace(fonts, "Arial", false, false)?.postscript_name).toBe("ArialMT");
  });

  it("does not exist for a style that the family lacks", () => {
    expect(findFace(ARIAL, "Arial", true, true)).toBeNull();
  });

  it("falls back to a face that exists when the family changes", () => {
    const impact = [systemFont("Impact", { postscript_name: "Impact" })];
    expect(resolveFace(impact, "Impact", true, true)?.postscript_name).toBe("Impact");
    expect(resolveFace(ARIAL, "Arial", true, true)?.postscript_name).toBe("Arial-BoldMT");
    expect(resolveFace(ARIAL, "Gone", false, false)).toBeNull();
  });
});

// Plan 177 A4, fix round 1, M1: a family with an offered and a not offered face.
// Oracle: controller call 2, "Symbol and ZapfDingbats are not offered for new
// text".
describe("a family with a Standard 14 face that has no letters", () => {
  const standard = (family: string) =>
    systemFont(family, { postscript_name: family, is_standard_14: true, names_itself: false });
  const installed = (family: string, postscript_name: string, over: Partial<SystemFont> = {}) =>
    systemFont(family, { postscript_name, names_itself: false, ...over });
  const both = (family: string, face: SystemFont) => [
    [standard(family), face],
    [face, standard(family)],
  ];

  it.each([
    ...both("Symbol", installed("Symbol", "SymbolMT")),
    ...both("ZapfDingbats", installed("ZapfDingbats", "ZapfDingbatsMT")),
  ])("gives the installed face, whatever the order of the list is (%#)", (first, second) => {
    const fonts = [first, second];
    const offered = fonts.find((font) => !font.is_standard_14)!;
    expect(familiesOf(fonts)).toEqual([{ family: offered.family, namesItself: false }]);
    expect(findFace(fonts, offered.family, false, false)).toBe(offered);
    expect(resolveFace(fonts, offered.family, false, false)).toBe(offered);
    expect(resolveFace(fonts, offered.family, true, true)).toBe(offered);
  });

  it("gives an installed face of another style before the Standard 14 one", () => {
    const boldOnly = installed("Symbol", "SymbolMT-Bold", { weight: 700 });
    expect(resolveFace([standard("Symbol"), boldOnly], "Symbol", false, false)).toBe(boldOnly);
    expect(findFace([standard("Symbol"), boldOnly], "Symbol", false, false)).toBeNull();
  });

  it("has no row and no face when the Standard 14 face is the only one", () => {
    const fonts = [standard("Symbol"), standard("ZapfDingbats")];
    expect(familiesOf(fonts)).toEqual([]);
    expect(resolveFace(fonts, "Symbol", false, false)).toBeNull();
    expect(findFace(fonts, "ZapfDingbats", false, false)).toBeNull();
  });

  it("still gives the faces of Helvetica, Times and Courier, also when no installed font was read", () => {
    for (const { family } of familiesOf(STANDARD_FACES)) {
      expect(resolveFace(STANDARD_FACES, family, false, false)?.family).toBe(family);
      expect(findFace(STANDARD_FACES, family, true, true)?.family).toBe(family);
    }
    expect(familiesOf(STANDARD_FACES).map((f) => f.family)).toEqual(["Courier", "Helvetica", "Times"]);
  });
});
