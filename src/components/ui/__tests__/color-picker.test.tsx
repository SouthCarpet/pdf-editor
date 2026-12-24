// The colour picker (plan 177 A4, step 4): the wheel, the HEX field and the
// opacity. jsdom has no layout, so the wheel gets a box of 200 x 200 pixels.
// Oracles: red is at the top of the wheel and the hue grows clockwise, white
// is in the middle.
import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { getRecentColors } from "@/lib/recentColors";
import { stubResizeObserver } from "@/test/resizeObserver";
import { ColorPicker } from "../color-picker";

const onChange = vi.fn<(color: string) => void>();

function Owner({ start, fill }: { start: string; fill: boolean }) {
  const [color, setColor] = useState(start);
  return (
    <ColorPicker
      label="Colour"
      toolKey="test"
      allowTransparent={fill}
      value={color}
      onChange={(next) => {
        onChange(next);
        setColor(next);
      }}
    />
  );
}

async function openPicker(start: string, { fill = false } = {}) {
  render(<Owner start={start} fill={fill} />);
  await userEvent.click(screen.getByRole("button", { name: "Pick Colour" }));
  const wheel = screen.getByRole("slider", { name: "Hue and saturation" });
  vi.spyOn(wheel, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 200, 200));
  return wheel;
}

const press = (wheel: HTMLElement, clientX: number, clientY: number) =>
  fireEvent.pointerDown(wheel, { clientX, clientY, button: 0, pointerId: 1 });

beforeEach(async () => {
  stubResizeObserver();
  localStorage.clear();
  onChange.mockReset();
  await i18n.changeLanguage("en-GB");
});

afterEach(() => {
  fireEvent.pointerUp(window);
  vi.unstubAllGlobals();
});

describe("the wheel", () => {
  it.each([
    ["the top", 100, 0, "#ff0000"],
    ["the right side", 200, 100, "#80ff00"],
    ["the bottom", 100, 200, "#00ffff"],
    ["the middle", 100, 100, "#ffffff"],
    ["half way up", 100, 50, "#ff8080"],
    ["a place outside the circle", 100, -500, "#ff0000"],
  ])("gives the colour of %s", async (_place, x, y, color) => {
    const wheel = await openPicker("#0000ff");
    press(wheel, x, y);
    expect(onChange).toHaveBeenLastCalledWith(color);
  });

  it("follows the pointer only while it is down", async () => {
    const wheel = await openPicker("#0000ff");
    fireEvent.pointerMove(wheel, { clientX: 100, clientY: 0 });
    expect(onChange).not.toHaveBeenCalled();
    press(wheel, 100, 0);
    fireEvent.pointerMove(wheel, { clientX: 100, clientY: 200 });
    expect(onChange).toHaveBeenLastCalledWith("#00ffff");
    fireEvent.pointerUp(wheel);
    fireEvent.pointerMove(wheel, { clientX: 100, clientY: 0 });
    expect(onChange).toHaveBeenCalledTimes(2);
  });

  it("keeps the brightness of the colour", async () => {
    const wheel = await openPicker("#800000");
    press(wheel, 100, 200);
    expect(onChange).toHaveBeenLastCalledWith("#008080");
  });

  it("gives a bright colour when the colour was black", async () => {
    const wheel = await openPicker("#000000");
    press(wheel, 100, 0);
    expect(onChange).toHaveBeenLastCalledWith("#ff0000");
  });

  it("turns the hue and changes the saturation with the arrow keys, and says both", async () => {
    const wheel = await openPicker("#ff0000");
    wheel.focus();
    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    expect(wheel).toHaveAttribute("aria-valuetext", "Hue 2 degrees, saturation 100 percent");
    await userEvent.keyboard("{ArrowLeft}{ArrowLeft}{ArrowLeft}");
    expect(wheel).toHaveAttribute("aria-valuetext", "Hue 359 degrees, saturation 100 percent");
    await userEvent.keyboard("{Shift>}{ArrowDown}{/Shift}{ArrowDown}");
    expect(wheel).toHaveAttribute("aria-valuetext", "Hue 359 degrees, saturation 89 percent");
    await userEvent.keyboard("{ArrowUp}");
    expect(wheel).toHaveAttribute("aria-valuetext", "Hue 359 degrees, saturation 90 percent");
  });

  it("keeps its arrow keys from the page, where they turn the pages and scroll", async () => {
    const wheel = await openPicker("#ff0000");
    const onPage = vi.fn();
    window.addEventListener("keydown", onPage);
    const isNotPrevented = fireEvent.keyDown(wheel, { key: "ArrowRight" });
    window.removeEventListener("keydown", onPage);
    expect(onPage).not.toHaveBeenCalled();
    expect(isNotPrevented).toBe(false);
  });

  it("keeps the hue while the brightness is at zero", async () => {
    const wheel = await openPicker("#0000ff");
    const brightness = screen.getByRole("slider", { name: "Brightness" });
    fireEvent.change(brightness, { target: { value: "0" } });
    expect(onChange).toHaveBeenLastCalledWith("#000000");
    fireEvent.change(brightness, { target: { value: "100" } });
    expect(onChange).toHaveBeenLastCalledWith("#0000ff");
    expect(wheel).toHaveAttribute("aria-valuetext", "Hue 240 degrees, saturation 100 percent");
  });
});

describe("the HEX field", () => {
  it.each([
    ["#1A2B3C", "#1a2b3c"],
    ["fa0", "#ffaa00"],
  ])("takes %s", async (typed, color) => {
    await openPicker("#000000");
    const field = screen.getByRole("textbox", { name: "HEX code" });
    await userEvent.clear(field);
    await userEvent.type(field, `${typed}{Enter}`);
    expect(onChange).toHaveBeenCalledExactlyOnceWith(color);
    expect(field).toHaveValue(color);
  });

  it.each(["#12", "#1a2b3g"])("goes back to the last colour after %s", async (typed) => {
    await openPicker("#dc2626");
    const field = screen.getByRole("textbox", { name: "HEX code" });
    await userEvent.clear(field);
    await userEvent.type(field, `${typed}{Enter}`);
    expect(onChange).not.toHaveBeenCalled();
    expect(field).toHaveValue("#dc2626");
  });

  it("takes the typed colour when a click outside closes the panel", async () => {
    await openPicker("#000000");
    const field = screen.getByRole("textbox", { name: "HEX code" });
    await userEvent.clear(field);
    await userEvent.type(field, "00ff00");
    fireEvent.pointerDown(document.body);
    expect(onChange).toHaveBeenCalledExactlyOnceWith("#00ff00");
  });
});

describe("the quick colours", () => {
  it("offers black, white, red, blue and green at the first start", async () => {
    await openPicker("#123456");
    expect(screen.getAllByRole("button", { name: /^Use / }).map((b) => b.getAttribute("aria-label"))).toEqual([
      "Use #000000",
      "Use #ffffff",
      "Use #dc2626",
      "Use #2563eb",
      "Use #16a34a",
    ]);
  });

  it("keeps one colour of a drag, the last one", async () => {
    const wheel = await openPicker("#0000ff");
    press(wheel, 100, 0);
    fireEvent.pointerMove(wheel, { clientX: 200, clientY: 100 });
    fireEvent.pointerMove(wheel, { clientX: 100, clientY: 200 });
    fireEvent.pointerUp(wheel);
    await userEvent.keyboard("{Escape}");
    expect(getRecentColors("test")).toEqual(["#00ffff"]);
  });
});

describe("a fill", () => {
  it("has an opacity and no fill", async () => {
    await openPicker("#ff0000", { fill: true });
    fireEvent.change(screen.getByRole("slider", { name: "Opacity" }), { target: { value: "50" } });
    expect(onChange).toHaveBeenLastCalledWith("#ff000080");
    await userEvent.click(screen.getByRole("button", { name: "No fill (transparent)" }));
    expect(onChange).toHaveBeenLastCalledWith("transparent");
  });

  it("keeps its opacity when the wheel gives another colour", async () => {
    const wheel = await openPicker("#ff000080", { fill: true });
    press(wheel, 100, 200);
    expect(onChange).toHaveBeenLastCalledWith("#00ffff80");
  });

  it("is the only colour with an opacity: a text has none", async () => {
    await openPicker("#ff0000");
    expect(screen.queryByRole("slider", { name: "Opacity" })).toBeNull();
    expect(screen.queryByRole("button", { name: "No fill (transparent)" })).toBeNull();
  });
});
