// The window gives the drag events of HTML to files from Windows
// (`dragDropEnabled` in tauri.conf.json), so they never come to a page. Plan
// 177 A6: Organize used them, and its drag never worked in the app.
import { expect, it } from "vitest";

const SOURCES = import.meta.glob<string>("/src/**/*.{ts,tsx}", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** An HTML element with `draggable`, and what a handler of the events reads. A
 * node of Konva has a name with a capital letter and its own drag. */
const FORMS = [/<[a-z]\w*\b[^<>]*\sdraggable\b/, /\bdataTransfer\b/, /\bonDrag(Over|Enter|Leave)=/];

it("no part of the app uses the drag events of HTML", () => {
  const live = Object.entries(SOURCES).filter(([path]) => !path.includes("__tests__"));
  expect(live.length).toBeGreaterThan(200);
  const found = live.filter(([, text]) => FORMS.some((form) => form.test(text)));
  expect(found.map(([path]) => path)).toEqual([]);
});

it("the forms find the old card of Organize", () => {
  const card = '<div\n  role="option"\n  draggable\n';
  expect(FORMS[0].test(card)).toBe(true);
});
