// Plan 177 A6, part P, controller call 36: one page has one main region, so a
// screen reader goes to one place. `Layout` has it around each page.
import { expect, it } from "vitest";

const sources = import.meta.glob("/src/**/*.tsx", { query: "?raw", import: "default", eager: true });

it("only the layout has a main region", () => {
  const files = Object.entries(sources as Record<string, string>)
    .filter(([path, text]) => !path.includes("__tests__") && /<main[\s>]|role="main"/.test(text))
    .map(([path]) => path);
  expect(files).toEqual(["/src/components/Layout.tsx"]);
});
