// Counted nouns of Projects and Pipeline in the plural form of the language.
// Oracle: CLDR plural rules (sk: 1 súbor, 2 až 4 súbory, 5 a viac súborov).
import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import i18n from "@/i18n";
import { useCountLabels } from "../useCountLabels";

afterEach(async () => {
  await i18n.changeLanguage("en-GB");
});

describe("useCountLabels", () => {
  it.each([
    ["en-GB", ["0 files", "1 file", "2 files", "5 files"]],
    ["en-US", ["0 files", "1 file", "2 files", "5 files"]],
    ["sk", ["0 súborov", "1 súbor", "2 súbory", "5 súborov"]],
  ])("counts files in %s", async (language, expected) => {
    await act(() => i18n.changeLanguage(language));
    const { result } = renderHook(() => useCountLabels());

    expect([0, 1, 2, 5].map((n) => result.current.files(n))).toEqual(expected);
  });

  it.each([
    ["pipelines", "2 predvoľby pipeline"],
    ["projects", "2 projekty"],
    ["steps", "2 kroky"],
  ] as const)("counts %s in Slovak", async (noun, expected) => {
    await act(() => i18n.changeLanguage("sk"));
    const { result } = renderHook(() => useCountLabels());

    expect(result.current[noun](2)).toBe(expected);
  });
});
