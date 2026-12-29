// Which field is under a point of the page. Oracle: plan 177 A6, call 20. The
// viewport is the real one of pdf.js, for a page of 600 x 800 points.
import { PageViewport } from "pdfjs-dist";
import { describe, expect, it } from "vitest";
import { formField } from "@/test/formField";
import { fieldAt, fieldsOnPage, pagesOfField } from "../formFieldBoxes";

function viewport(scale: number, rotation = 0): PageViewport {
  return new PageViewport({ viewBox: [0, 0, 600, 800], userUnit: 1, scale, rotation });
}

describe("fieldsOnPage", () => {
  it("gives the box in points of the screen, from the top of the page", () => {
    const [field] = fieldsOnPage([formField({ rect: [100, 600, 240, 622] })], 0, viewport(2));
    expect(field).toEqual({ fieldId: "10:0", box: { x: 200, y: 356, width: 280, height: 44 } });
  });

  it("gives each box of one field on this page, and none of another page", () => {
    const boxes = [
      { page_index: 0, rect: [10, 10, 20, 20] },
      { page_index: 1, rect: [30, 30, 40, 40] },
      { page_index: 0, rect: [50, 50, 60, 60] },
    ] as ReturnType<typeof formField>["boxes"];
    expect(fieldsOnPage([formField({ boxes })], 0, viewport(1))).toHaveLength(2);
    expect(fieldsOnPage([formField({ boxes })], 1, viewport(1))).toHaveLength(1);
    expect(fieldsOnPage([formField({ boxes })], 2, viewport(1))).toHaveLength(0);
  });
});

describe("fieldAt", () => {
  const box = (fieldId: string, x: number) => ({ fieldId, box: { x, y: 0, width: 100, height: 20 } });

  it.each([
    [0, 0, "a"],
    [40, 10, "a"],
    [100, 20, "b"], // Both have this point: the last one of the file is on top.
    [150, 20, "b"],
    [150, 21, null],
    [151, 10, null],
    [-1, 10, null],
  ])("the point %i, %i belongs to %s", (x, y, fieldId) => {
    expect(fieldAt([box("a", 0), box("b", 50)], x, y)).toBe(fieldId);
  });
});

it("a field with two boxes on one page names that page once", () => {
  const rect = [0, 0, 1, 1] as ReturnType<typeof formField>["rect"];
  const boxes = [4, 1, 4, null].map((page_index) => ({ page_index, rect }));
  expect(pagesOfField(formField({ boxes }))).toEqual([4, 1]);
  expect(pagesOfField(formField({ page_index: null }))).toEqual([]);
});
