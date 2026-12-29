// Plan 177 A6, part N: what Compare > Text says. The texts come from the brief:
// two equal files say "no difference", and a scan says that it has no text.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import type { TextDiffResult } from "@/bindings";
import i18n from "@/i18n";
import { TextDifferences } from "../TextDifferences";

const WITH_TEXT = { has_text: true, picture_pages: [] };
const EQUAL: TextDiffResult = { pages: [], left: WITH_TEXT, right: WITH_TEXT };
const NO_DIFFERENCE = "No text differences were found.";

describe("the result of a text comparison", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
  });

  it("says that two documents with the same words have no difference", () => {
    render(<TextDifferences result={EQUAL} />);

    expect(screen.getByText(NO_DIFFERENCE)).toBeInTheDocument();
  });

  it("says that a scan has no text and does not say that it is equal", () => {
    const scan = { has_text: false, picture_pages: [1, 2] };
    render(<TextDifferences result={{ ...EQUAL, right: scan }} />);

    expect(screen.getByRole("status")).toHaveTextContent(/Right document: no text was found/);
    expect(screen.queryByText(NO_DIFFERENCE)).not.toBeInTheDocument();
  });

  it("names the pages that are a picture in a document with text", () => {
    render(<TextDifferences result={{ ...EQUAL, left: { has_text: true, picture_pages: [2, 7] } }} />);

    expect(screen.getByRole("status")).toHaveTextContent(/Left document: pages 2, 7/);
  });

  it("shows the changed words under the number of their page, with a word for each kind", () => {
    const changes = [
      { kind: "removed" as const, text: "100" },
      { kind: "added" as const, text: "250" },
    ];
    render(<TextDifferences result={{ ...EQUAL, pages: [{ page: 3, changes }] }} />);

    expect(screen.getByRole("heading", { name: "Page 3" })).toBeInTheDocument();
    const [removed, added] = screen.getAllByRole("listitem");
    expect(removed).toHaveTextContent("100");
    expect(removed).toContainElement(screen.getByRole("img", { name: "Only in the left document" }));
    expect(added).toHaveTextContent("250");
    expect(added).toContainElement(screen.getByRole("img", { name: "Only in the right document" }));
  });

  it("shows the first pages of a long list and the rest after a click", async () => {
    const pages = Array.from({ length: 30 }, (_, index) => ({
      page: index + 1,
      changes: [{ kind: "added" as const, text: `word ${index + 1}` }],
    }));
    render(<TextDifferences result={{ ...EQUAL, pages }} />);
    expect(screen.queryByText("word 30")).not.toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Show 5 more pages" }));

    expect(screen.getByText("word 30")).toBeInTheDocument();
  });
});
