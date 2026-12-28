// The one rule for a list of pages that a user types, such as "1-3, 5". The
// numbers are the ones that the user sees, from 1. Rust has the same rule for
// the pages of the file (`src-tauri/src/services/pages.rs`).
import type { PageChoice } from "@/bindings";

/** Why a list is no list of pages: nothing in it, a text that is no number, or
 * a page that the document does not have. */
export type PageListProblem = "empty" | "wrong" | { missing: number };

export type PageList =
  | { pages: number[]; problem: null }
  | { pages: null; problem: PageListProblem };

/** The limit when nobody knows the number of pages: a typing error such as
 * "1-9999999999" must not fill the memory. */
const MOST_PAGES = 100_000;

const PART = /^(\d+)(?:\s*-\s*(\d+))?$/;

const wrong = (problem: PageListProblem): PageList => ({ pages: null, problem });

/** The first of `pages` that a document with `total` pages does not have. */
export function missingPage(pages: number[], total = MOST_PAGES): number | undefined {
  return pages.find((page) => page < 1 || page > total);
}

/** Reads "1-3, 5" as 1, 2, 3 and 5: each page once and in the order of the
 * document. "3-1" is the same range as "1-3". */
export function readPageList(text: string, total?: number): PageList {
  const parts = text.split(",").map((part) => part.trim()).filter(Boolean);
  if (parts.length === 0) return wrong("empty");
  const pages = new Set<number>();
  for (const part of parts) {
    const found = PART.exec(part);
    if (!found) return wrong("wrong");
    const ends = [Number(found[1]), Number(found[2] ?? found[1])];
    const missing = missingPage(ends, total);
    if (missing !== undefined) return wrong({ missing });
    for (let page = Math.min(...ends); page <= Math.max(...ends); page++) pages.add(page);
  }
  return { pages: [...pages].sort((a, b) => a - b), problem: null };
}

/** What a form of pages holds. The text stays when the user looks at another
 * choice. */
export interface PageChoiceValue {
  which: "all" | "odd" | "even" | "range";
  text: string;
}

export const ALL_PAGES: PageChoiceValue = { which: "all", text: "" };

/** The value for Rust. A wrong text gives no page, and Rust stops with a
 * message: a Pipeline can run while its form shows an error. */
export function toPageChoice({ which, text }: PageChoiceValue): PageChoice {
  return which === "range" ? { list: readPageList(text).pages ?? [] } : which;
}

export function pageChoiceProblem(
  { which, text }: PageChoiceValue,
  total?: number,
): PageListProblem | null {
  return which === "range" ? readPageList(text, total).problem : null;
}
