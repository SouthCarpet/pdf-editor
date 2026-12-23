import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { workingSource } from "@/lib/documentFiles";
import { useDocuments } from "@/stores/documentStore";
import { ExtractPageCard, ExtractPanel } from "../ExtractPanel";
import { parsePageRanges } from "../extractSelection";

const mocks = vi.hoisted(() => ({
  loadPdf: vi.fn(),
  save: vi.fn(),
  extractPagesCmd: vi.fn(),
}));

vi.mock("@/hooks/usePdfDocument", () => ({
  usePdfDocument: (...args: unknown[]) => {
    mocks.loadPdf(...args);
    return { pdf: { numPages: 12 }, numPages: 12 };
  },
}));
vi.mock("../../PdfViewer", () => ({
  PdfViewer: ({ pageIndex }: { pageIndex: number }) => (
    <div data-testid={`thumbnail-${pageIndex}`} />
  ),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: (...args: unknown[]) => mocks.save(...args),
}));
vi.mock("@/bindings", () => ({
  commands: { extractPagesCmd: (...args: unknown[]) => mocks.extractPagesCmd(...args) },
}));

const DOC = "C:\\input.pdf";
const SAVED = "C:\\input.saved.pdf";

describe("parsePageRanges", () => {
  it.each([
    ["1-3, 5", 6, [0, 1, 2, 4]],
    ["0, 99", 5, [0, 4]],
    ["5-3", 6, [2, 3, 4]],
    ["2, nope, 4-x, 6", 6, [1, 5]],
    ["", 6, []],
  ])("parses %j", (text, count, expected) => {
    expect([...parsePageRanges(text, count)]).toEqual(expected);
  });
});

describe("ExtractPanel selection", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
  });

  it("selects all, clears, and inverts", async () => {
    const user = userEvent.setup();
    render(<ExtractPanel docPath="C:\\input.pdf" pageCount={3} />);
    const inputs = screen.getAllByRole("checkbox").filter((node) => node.tagName === "INPUT");

    await user.click(screen.getByRole("button", { name: "Select all" }));
    inputs.forEach((input) => expect(input).toBeChecked());
    await user.click(screen.getByRole("button", { name: "Clear selection" }));
    inputs.forEach((input) => expect(input).not.toBeChecked());
    await user.click(inputs[0]);
    await user.click(screen.getByRole("button", { name: "Invert selection" }));
    expect(inputs[0]).not.toBeChecked();
    expect(inputs[1]).toBeChecked();
    expect(inputs[2]).toBeChecked();
  });
});

describe("ExtractPanel and the shown file", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 3, dirty: false });
    mocks.loadPdf.mockReset();
    mocks.save.mockReset();
    mocks.extractPagesCmd.mockReset();
  });

  // Fix round 1, finding 4: a save over the shown file keeps its path and
  // writes new bytes, so the page cards load the file again.
  it("the page cards read the shown file again after a save over the same file", () => {
    render(<ExtractPanel docPath={DOC} pageCount={3} />);
    expect(mocks.loadPdf).toHaveBeenLastCalledWith(DOC, DOC, 0, workingSource);

    act(() => useDocuments.getState().setSavedPath(DOC, DOC));

    expect(mocks.loadPdf).toHaveBeenLastCalledWith(DOC, DOC, 1, workingSource);
  });

  // After a save as, the tab shows the saved file: Extract takes its pages.
  it("extracts the pages of the shown file after a save as", async () => {
    const user = userEvent.setup();
    useDocuments.getState().setSavedPath(DOC, SAVED);
    mocks.save.mockResolvedValue("C:\\input.extract.pdf");
    mocks.extractPagesCmd.mockResolvedValue({ status: "ok", data: null });
    render(<ExtractPanel docPath={DOC} pageCount={3} />);

    expect(mocks.loadPdf).toHaveBeenLastCalledWith(DOC, SAVED, 1, workingSource);
    await user.click(screen.getByRole("button", { name: "Select all" }));
    await user.click(screen.getByRole("button", { name: "Extract 3 pages" }));

    expect(mocks.extractPagesCmd).toHaveBeenCalledWith(
      expect.objectContaining({ input: SAVED, pages: [1, 2, 3] }),
    );
  });
});

function CardHarness() {
  const [selected, setSelected] = useState(false);
  return (
    <ExtractPageCard
      pdf={{ numPages: 12 } as never}
      index={2}
      pageCount={12}
      selected={selected}
      onToggle={() => setSelected((value) => !value)}
    />
  );
}

describe("ExtractPageCard", () => {
  it("shows the slash label and toggles when the card is clicked", async () => {
    const user = userEvent.setup();
    render(<CardHarness />);
    const label = screen.getByText("3 / 12");
    const card = label.closest('[role="checkbox"]');
    expect(card).toHaveAttribute("aria-checked", "false");
    await user.click(label);
    expect(card).toHaveAttribute("aria-checked", "true");
    expect(screen.getByTestId("thumbnail-2")).toBeInTheDocument();
  });
});
