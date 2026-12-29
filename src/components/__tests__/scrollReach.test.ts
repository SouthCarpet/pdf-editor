// A scroll area starts at its left and top edge. Content that is centred with
// no `safe` and is wider than the area goes over that edge, and no scroll
// reaches the part. Plan 177 A6, call 21: the left part of a page at 400 %.
import { expect, it } from "vitest";

const SOURCES = import.meta.glob<string>("/src/**/*.tsx", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Class names in one string that scroll and centre with no `safe`. */
function hidesItsStart(text: string): string[] {
  const strings = text.match(/"[^"\n]*"|`[^`]*`/g) ?? [];
  return strings.filter(
    (names) =>
      /\boverflow-(x-|y-)?(auto|scroll)\b/.test(names) &&
      /\b(justify|items|content|place-content)-center(?!-safe)\b/.test(names),
  );
}

it("the left part of a wide page is in reach: no scroll area centres over its edge", () => {
  const live = Object.entries(SOURCES).filter(([path]) => !path.includes("__tests__"));
  expect(live.length).toBeGreaterThan(100);
  const found = live.flatMap(([path, text]) => hidesItsStart(text).map((names) => `${path}: ${names}`));
  expect(found).toEqual([]);
});

it("the search finds the old page area", () => {
  expect(hidesItsStart('<main className="flex justify-center overflow-auto">')).toHaveLength(1);
  expect(hidesItsStart('<main className="flex justify-center-safe overflow-auto">')).toHaveLength(0);
});
