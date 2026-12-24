// What a person can type in the size field (plan 177 A4, step 4).
import { describe, expect, it } from "vitest";
import { formatSize, parseSize } from "../textSize";

describe("parseSize", () => {
  it.each([
    ["12", 12],
    ["12,5", 12.5],
    ["12.5", 12.5],
    [" 10 ", 10],
    ["007", 7],
  ])("size_field_accepts_comma_and_point: %s", (text, size) => {
    expect(parseSize(text)).toBe(size);
  });

  it.each([
    ["3.9", 4],
    ["0", 4],
    ["4", 4],
    ["400", 400],
    ["400.5", 400],
    ["99999", 400],
  ])("size_range_4_to_400: %s", (text, size) => {
    expect(parseSize(text)).toBe(size);
  });

  it.each(["", " ", "abc", "12pt", "1.2.3", "1,2,3", "-12", "1e2", "."])("refuses %j", (text) => {
    expect(parseSize(text)).toBeNull();
  });
});

describe("formatSize", () => {
  it("writes the decimal sign of the language", () => {
    expect(formatSize(12.5, "sk")).toBe("12,5");
    expect(formatSize(12.5, "en-GB")).toBe("12.5");
  });

  it("writes no digits after a whole number", () => {
    expect(formatSize(12, "sk")).toBe("12");
  });
});
