import { describe, expect, it } from "vitest";
import { isNewerVersion } from "../version";

// Oracle: plan 177 A2, task 2: numbers are compared, not text. A text that
// is no X.Y.Z version is newer than nothing, and every version is newer
// than it, so a damaged stored value never hides an update.
describe("isNewerVersion", () => {
  it.each([
    ["1.2.2", "1.2.1", true],
    ["1.2.1", "1.2.1", false],
    ["1.2.0", "1.2.1", false],
    ["1.10.0", "1.9.0", true],
    ["1.9.0", "1.10.0", false],
    ["2.0.0", "1.99.99", true],
    ["1.99.99", "2.0.0", false],
    ["1.2.10", "1.2.9", true],
    ["1.2.2", "damaged", true],
    ["damaged", "1.2.2", false],
    ["1.2.2", "", true],
  ])("%s newer than %s: %s", (a, b, expected) => {
    expect(isNewerVersion(a, b)).toBe(expected);
  });
});
