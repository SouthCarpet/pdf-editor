// Oracle: the table "States and damaged input" of plan 177 A6 part N.
import { describe, expect, it } from "vitest";
import { ALL_PAGES, pageChoiceProblem, readPageList, toPageChoice } from "../pageList";

describe("a list of pages that the user types", () => {
  it.each([
    ["3", [3]],
    ["1-3, 5", [1, 2, 3, 5]],
    ["1,3,5-7", [1, 3, 5, 6, 7]],
    ["3-1", [1, 2, 3]],
    ["1,1", [1]],
    ["5,1,3", [1, 3, 5]],
    [" 2 - 4 ", [2, 3, 4]],
    ["10", [10]],
  ])("reads %j", (text, pages) => {
    expect(readPageList(text, 10)).toEqual({ pages, problem: null });
  });

  it.each([
    ["", "empty"],
    ["   ", "empty"],
    [",", "empty"],
    ["abc", "wrong"],
    ["1, x", "wrong"],
    ["1-2-3", "wrong"],
    ["-2", "wrong"],
    ["1e1", "wrong"],
    ["1.5", "wrong"],
    ["0", { missing: 0 }],
    ["99", { missing: 99 }],
    ["5-12", { missing: 12 }],
    ["1-9999999999", { missing: 9999999999 }],
  ])("refuses %j", (text, problem) => {
    expect(readPageList(text, 10)).toEqual({ pages: null, problem });
  });

  it("does not fill the memory when nobody knows the number of pages", () => {
    expect(readPageList("1-9999999999").problem).toEqual({ missing: 9999999999 });
  });
});

describe("the choice of pages", () => {
  it("goes to Rust as a word or as a list", () => {
    expect(toPageChoice(ALL_PAGES)).toBe("all");
    expect(toPageChoice({ which: "even", text: "7" })).toBe("even");
    expect(toPageChoice({ which: "range", text: "2-3" })).toEqual({ list: [2, 3] });
    expect(toPageChoice({ which: "range", text: "two" })).toEqual({ list: [] });
  });

  it("has a problem only when its text counts", () => {
    expect(pageChoiceProblem({ which: "all", text: "99" }, 5)).toBeNull();
    expect(pageChoiceProblem({ which: "range", text: "99" }, 5)).toEqual({ missing: 99 });
  });
});
