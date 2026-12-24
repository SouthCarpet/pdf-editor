// The size field (plan 177 A4, step 4). The harness keeps the size like the
// real owner of the field does, and shows each size that the text gets.
import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { stubResizeObserver } from "@/test/resizeObserver";
import { FontSizeField } from "../font-size-field";

const onChange = vi.fn<(size: number) => void>();

function Owner({ start }: { start: number }) {
  const [size, setSize] = useState(start);
  return (
    <FontSizeField
      value={size}
      onChange={(next) => {
        onChange(next);
        setSize(next);
      }}
    />
  );
}

function open(start = 14) {
  render(<Owner start={start} />);
  return screen.getByRole("textbox", { name: "Font size" });
}

async function typeSize(field: HTMLElement, text: string) {
  await userEvent.clear(field);
  if (text !== "") await userEvent.type(field, text);
}

beforeEach(async () => {
  stubResizeObserver();
  onChange.mockReset();
  await i18n.changeLanguage("en-GB");
});

afterEach(() => vi.unstubAllGlobals());

describe("typing a size", () => {
  it("size_field_does_not_change_the_text_while_typing", async () => {
    const field = open();
    await typeSize(field, "1");
    expect(field).toHaveValue("1");
    expect(onChange).not.toHaveBeenCalled();
    await userEvent.type(field, "2{Enter}");
    expect(field).toHaveValue("12");
    expect(onChange).toHaveBeenCalledExactlyOnceWith(12);
  });

  it("takes the size when the focus leaves the field", async () => {
    const field = open();
    await typeSize(field, "20");
    await userEvent.tab();
    expect(onChange).toHaveBeenCalledExactlyOnceWith(20);
  });

  it.each([
    ["12,5", "12.5"],
    ["3.9", "4"],
    ["400.5", "400"],
  ])("shows %s as %s after Enter", async (typed, shown) => {
    const field = open();
    await typeSize(field, typed);
    await userEvent.keyboard("{Enter}");
    expect(field).toHaveValue(shown);
  });

  it.each(["", "abc", "-5", "1.2.3"])("goes back to the last size after %j", async (typed) => {
    const field = open();
    await typeSize(field, typed);
    await userEvent.keyboard("{Enter}");
    expect(field).toHaveValue("14");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("takes back the typed text with Escape", async () => {
    const field = open();
    await typeSize(field, "99");
    await userEvent.keyboard("{Escape}");
    expect(field).toHaveValue("14");
    await userEvent.tab();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("gives the typed size to a save that starts with Ctrl+S", async () => {
    const field = open();
    await typeSize(field, "30");
    await userEvent.keyboard("{Control>}s{/Control}");
    expect(onChange).toHaveBeenCalledExactlyOnceWith(30);
  });

  it("shows a decimal comma in Slovak", async () => {
    await i18n.changeLanguage("sk");
    render(<Owner start={12.5} />);
    expect(screen.getByRole("textbox", { name: "Veľkosť písma" })).toHaveValue("12,5");
  });
});

describe("minus and plus", () => {
  it("changes the size by one point", async () => {
    open(14);
    await userEvent.click(screen.getByRole("button", { name: "Increase font size" }));
    expect(onChange).toHaveBeenLastCalledWith(15);
    await userEvent.click(screen.getByRole("button", { name: "Decrease font size" }));
    expect(onChange).toHaveBeenLastCalledWith(14);
  });

  it("goes to the next whole size", async () => {
    open(12.5);
    await userEvent.click(screen.getByRole("button", { name: "Increase font size" }));
    expect(onChange).toHaveBeenLastCalledWith(13);
  });

  it("stops at 4 and at 400", () => {
    const { unmount } = render(<Owner start={4} />);
    expect(screen.getByRole("button", { name: "Decrease font size" })).toBeDisabled();
    unmount();
    render(<Owner start={400} />);
    expect(screen.getByRole("button", { name: "Increase font size" })).toBeDisabled();
  });

  it("starts from the size that was just typed", async () => {
    const field = open(14);
    await typeSize(field, "30");
    await userEvent.click(screen.getByRole("button", { name: "Increase font size" }));
    expect(onChange.mock.calls).toEqual([[30], [31]]);
  });
});

describe("the list of sizes", () => {
  it("offers the usual sizes and sets the chosen one", async () => {
    open(12);
    await userEvent.click(screen.getByRole("button", { name: "Choose a font size" }));
    expect(screen.getAllByRole("option").map((row) => row.textContent)).toEqual(
      ["8", "9", "10", "11", "12", "14", "16", "18", "20", "24", "28", "36", "48", "72"],
    );
    expect(screen.getByRole("option", { name: "12" })).toHaveAttribute("aria-selected", "true");
    await userEvent.click(screen.getByRole("option", { name: "24" }));
    expect(onChange).toHaveBeenCalledExactlyOnceWith(24);
  });

  it("works with the arrow keys and Enter", async () => {
    open(12);
    await userEvent.click(screen.getByRole("button", { name: "Choose a font size" }));
    await userEvent.keyboard("{ArrowDown}{ArrowDown}{Enter}");
    expect(onChange).toHaveBeenCalledExactlyOnceWith(16);
  });
});
