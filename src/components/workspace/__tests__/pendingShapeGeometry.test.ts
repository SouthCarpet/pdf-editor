// Plan 177 A4 part S: which items are shapes, and where a shape is.
import { expect, it } from "vitest";
import { shape, SHAPE_KINDS } from "@/test/shapeFixtures";
import { isShape, shapeBox, shapesOnPage } from "../pendingShapeGeometry";

it("gives a rectangle with swapped corners its normal box", () => {
  expect(shapeBox(shape("square", { rect: [320, 340, 200, 300] }))).toEqual([200, 300, 320, 340]);
});

it("gives a note the square of 20 pt that the file holds", () => {
  expect(shapeBox(shape("note"))).toEqual([200, 300, 220, 320]);
});

it("knows the six kinds, and takes the shapes of one page", () => {
  const all = SHAPE_KINDS.map((kind) => shape(kind));
  expect(all.every(isShape)).toBe(true);
  const text = { type: "free_text", page: 0, __clientId: "text" } as Parameters<typeof shapesOnPage>[0][0];
  const other = shape("line", { page: 1 }, "other page");
  expect(shapesOnPage([text, other, shape("ink")], 0).map((item) => item.__clientId)).toEqual(["ink"]);
});
