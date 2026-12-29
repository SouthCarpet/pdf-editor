// Plan 177 A6, call 19: Organize with one grid, one selection, the keyboard and
// the pointer. The expected texts are the ones of en-GB.
import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { historyStore } from "@/stores/historyStore";
import { useOrganizeStore } from "@/stores/organizeStore";
import { PICTURE_BOX, ROW_HEIGHT } from "../gridLayout";
import {
  activePage,
  card,
  cardNames,
  cards,
  changes,
  DOC,
  fakePdf,
  focusedName,
  grid,
  LARGE,
  press,
  scrollGrid,
  selectedNames,
  settle,
  showOrganize,
  stubGridSize,
} from "./organizeScreen";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const undo = () => act(() => historyStore.getState().undo(DOC));

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  historyStore.setState({ byDoc: {} });
  useOrganizeStore.setState({ byDoc: {} });
  stubGridSize(LARGE);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("the grid", () => {
  it.each([1, 2, 12, 13])("shows each of %i pages once", (count) => {
    showOrganize(fakePdf(count).pdf);
    expect(cardNames()).toEqual(Array.from({ length: count }, (_, page) => `Page ${page + 1}`));
  });

  // Input: 1,000 pages in a grid of 8 columns whose room holds two rows and a
  // part of the third. Expected: the rows in view and two rows below them.
  it("organize_1000_pages_draws_only_the_visible", async () => {
    const { pdf, drawn } = fakePdf(1000);
    showOrganize(pdf);
    await act(async () => {});
    expect(cards()).toHaveLength(5 * 8);
    expect(Math.max(...drawn)).toBe(40);

    scrollGrid(60 * ROW_HEIGHT);
    await act(async () => {});
    expect(cardNames()[0]).toBe("Page 465");
    expect(cards().length).toBeLessThanOrEqual(8 * 8);
    expect(drawn.length).toBeLessThanOrEqual(40 + 8 * 8);
  });

  it("stops the picture of a card that leaves the view", async () => {
    const { pdf, drawn, cancelled } = fakePdf(1000, { finishes: false });
    showOrganize(pdf);
    await act(async () => {});
    expect(cancelled).toEqual([]);
    scrollGrid(60 * ROW_HEIGHT);
    expect([...cancelled].sort((a, b) => a - b)).toEqual(drawn.slice(0, 40));
  });

  it("keeps the selection and the focus when their card is out of the document", () => {
    showOrganize(fakePdf(1000).pdf);
    fireEvent.click(card("Page 3"));
    act(() => grid().focus());
    scrollGrid(60 * ROW_HEIGHT);
    expect(screen.queryByRole("option", { name: "Page 3" })).toBeNull();
    expect(grid()).toHaveFocus();
    expect(screen.getByText("1 page selected")).toBeVisible();

    press("ArrowRight");
    expect(focusedName()).toBe("Page 4");
    expect(selectedNames()).toEqual(["Page 3"]);
  });

  it("shows a page of the file with its turn and the new turn on top", async () => {
    const { pdf } = fakePdf(1, { rotate: 90 });
    const page = await pdf.getPage(1);
    const viewport = vi.spyOn(page, "getViewport");
    vi.spyOn(pdf, "getPage").mockResolvedValue(page);
    showOrganize(pdf);
    fireEvent.click(cards()[0]);
    fireEvent.click(button("Rotate right"));
    await act(async () => {});
    expect(viewport).toHaveBeenLastCalledWith(expect.objectContaining({ rotation: 180 }));
  });
});

describe("pages of three sizes in one file", () => {
  // A receipt, A4 and a wide plan. Expected: each picture is inside the place
  // of a card and has the proportions of its page.
  it("keeps each page in its card, also when it is turned", async () => {
    const sizes = [[200, 900], [595, 842], [2384, 842]] as const;
    showOrganize(fakePdf(3, { sizes }).pdf);
    await act(async () => {});
    const pictures = () => Array.from(document.querySelectorAll("canvas"));
    const fits = ({ width, height }: HTMLCanvasElement) =>
      width <= PICTURE_BOX.width && height <= PICTURE_BOX.height;
    expect(pictures().map(fits)).toEqual([true, true, true]);
    const shape = pictures().map(({ width, height }) => (width / height).toFixed(1));
    expect(shape).toEqual(["0.2", "0.7", "2.8"]);

    press("a", { ctrlKey: true });
    fireEvent.click(button("Rotate right"));
    await act(async () => {});
    expect(pictures().map(fits)).toEqual([true, true, true]);
    expect(pictures()[2].height).toBeGreaterThan(pictures()[2].width);
  });
});

describe("the words of a card", () => {
  it("says the new place, and the old one when it differs", () => {
    showOrganize(fakePdf(4).pdf);
    fireEvent.click(card("Page 4"));
    press("ArrowUp", { ctrlKey: true });
    expect(cardNames()).toEqual(["Page 1, was 4", "Page 2, was 1", "Page 3, was 2", "Page 4, was 3"]);
    expect(changes()).toBe("1 change waits");
  });

  it("keeps a deleted page at its place, with the word and the way back", () => {
    showOrganize(fakePdf(3).pdf);
    fireEvent.click(card("Page 2"));
    fireEvent.click(button("Delete"));
    expect(cardNames()).toEqual(["Page 1", "was 2, Deleted", "Page 2, was 3"]);
    expect(changes()).toBe("1 change waits");

    fireEvent.click(button("Put back"));
    expect(cardNames()).toEqual(["Page 1", "Page 2", "Page 3"]);
    expect(changes()).toBe("No changes");
    expect(button("Apply changes")).toBeDisabled();
  });

  it("names a copy, a blank page and a turned page", () => {
    showOrganize(fakePdf(2).pdf);
    fireEvent.click(card("Page 2"));
    fireEvent.click(button("Duplicate"));
    fireEvent.click(button("Rotate left"));
    fireEvent.click(button("Insert blank page"));
    expect(cardNames()).toEqual([
      "Page 1",
      "Page 2, Turned left",
      "Page 3, Blank page",
      "Page 4, Copy of page 2",
    ]);
    expect(changes()).toBe("3 changes wait");
  });

  it("refuses a document with no page and says why", () => {
    showOrganize(fakePdf(3).pdf);
    act(() => grid().focus());
    press("a", { ctrlKey: true });
    press("Delete");
    expect(screen.getByRole("alert")).toHaveTextContent("A PDF needs at least one page. Put one page back.");
    expect(button("Apply changes")).toBeDisabled();
    // With no page left there is no place to move to.
    const place = screen.getByRole("textbox", { name: "Move to place" });
    expect(place).toBeDisabled();
    expect(place).toHaveAttribute("placeholder", "");
    press("Delete");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(changes()).toBe("No changes");
  });
});

describe("the keyboard", () => {
  it("goes in two directions and to both ends", () => {
    showOrganize(fakePdf(1000).pdf);
    const places = [
      ["ArrowRight", "Page 2"],
      ["ArrowDown", "Page 10"],
      ["ArrowLeft", "Page 9"],
      ["ArrowUp", "Page 1"],
      ["ArrowUp", "Page 1"],
      ["PageDown", "Page 17"],
      ["End", "Page 1000"],
      ["ArrowRight", "Page 1000"],
      ["Home", "Page 1"],
    ];
    for (const [key, name] of places) {
      press(key);
      expect(focusedName(), key).toBe(name);
    }
    expect(changes()).toBe("No changes");
  });

  it("selects with Space, a range with Shift and all with Ctrl+A", () => {
    showOrganize(fakePdf(12).pdf);
    press("ArrowRight");
    press(" ");
    expect(selectedNames()).toEqual(["Page 2"]);
    press("ArrowRight", { shiftKey: true });
    press("ArrowRight", { shiftKey: true });
    expect(selectedNames()).toEqual(["Page 2", "Page 3", "Page 4"]);
    press("a", { ctrlKey: true });
    expect(selectedNames()).toHaveLength(12);
    press(" ");
    expect(selectedNames()).toHaveLength(11);
  });

  it("moves the page with the focus and says the new place", () => {
    showOrganize(fakePdf(12).pdf);
    press("ArrowRight", { ctrlKey: true });
    expect(cardNames().slice(0, 3)).toEqual(["Page 1, was 2", "Page 2, was 1", "Page 3"]);
    expect(screen.getByText("The page is now at place 2.")).toBeInTheDocument();
    expect(focusedName()).toBe("Page 2, was 1");
  });

  it("moves page 900 of 1,000 to place 2 and shows it there", async () => {
    const user = userEvent.setup();
    showOrganize(fakePdf(1000).pdf);
    act(() => grid().focus());
    press("End");
    for (let row = 0; row < 12; row += 1) press("ArrowUp");
    for (let page = 904; page > 900; page -= 1) press("ArrowLeft");
    expect(focusedName()).toBe("Page 900");
    press(" ");
    await user.type(screen.getByRole("textbox", { name: "Move to place" }), "2{Enter}");
    settle();
    expect(focusedName()).toBe("Page 2, was 900");
    expect(changes()).toBe("1 change waits");
  });
});

describe("the pointer", () => {
  it("takes one page, a range with Shift and single pages with Ctrl", () => {
    showOrganize(fakePdf(4).pdf);
    fireEvent.click(cards()[0]);
    fireEvent.click(cards()[2], { shiftKey: true });
    expect(selectedNames()).toEqual(["Page 1", "Page 2", "Page 3"]);
    fireEvent.click(cards()[3], { ctrlKey: true });
    fireEvent.click(cards()[1], { ctrlKey: true });
    expect(selectedNames()).toEqual(["Page 1", "Page 3", "Page 4"]);
    fireEvent.click(cards()[1]);
    expect(selectedNames()).toEqual(["Page 2"]);
  });

  /** The middle of the card at `index`, moved by `side` of its width. */
  const at = (index: number, side = 0) => ({
    clientX: ((index % 8) + 0.5 + side) * (LARGE.width / 8),
    clientY: (Math.floor(index / 8) + 0.5) * ROW_HEIGHT - grid().scrollTop,
    pointerId: 1,
    button: 0,
    buttons: 1,
  });

  it("drags the selected pages before another one, with no drag of HTML", () => {
    showOrganize(fakePdf(12).pdf);
    grid().setPointerCapture = () => {};
    expect(document.querySelector("[draggable]")).toBeNull();
    fireEvent.click(cards()[0]);
    fireEvent.click(cards()[1], { shiftKey: true });
    fireEvent.pointerDown(cards()[0], at(0));
    fireEvent.pointerMove(grid(), at(9, -0.3));
    expect(screen.getByText("2 pages")).toBeVisible();
    fireEvent.pointerUp(grid(), at(9, -0.3));
    expect(cardNames().slice(6, 10)).toEqual(["Page 7, was 9", "Page 8, was 1", "Page 9, was 2", "Page 10"]);
    expect(changes()).toBe("2 changes wait");
    undo();
    expect(changes()).toBe("No changes");
  });

  it("a small move of the pointer is a click and no drag", () => {
    showOrganize(fakePdf(12).pdf);
    fireEvent.pointerDown(cards()[0], at(0));
    fireEvent.pointerMove(grid(), { ...at(0), clientX: at(0).clientX + 3 });
    fireEvent.pointerUp(grid(), { ...at(0), clientX: at(0).clientX + 3 });
    expect(changes()).toBe("No changes");
  });

  it("moves no page when the button went up outside the grid", () => {
    showOrganize(fakePdf(12).pdf);
    fireEvent.pointerDown(cards()[0], at(0));
    fireEvent.pointerMove(grid(), { ...at(9, -0.3), buttons: 0 });
    fireEvent.pointerMove(grid(), at(9, -0.3));
    fireEvent.pointerUp(grid(), at(9, -0.3));
    expect(changes()).toBe("No changes");
  });

  it("scrolls at its edge, so a page gets to a place out of view", () => {
    let frame: FrameRequestCallback = () => {};
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((step) => {
      frame = step;
      return 1;
    });
    showOrganize(fakePdf(1000).pdf);
    grid().setPointerCapture = () => {};
    fireEvent.pointerDown(cards()[0], at(0));
    const edge = { ...at(0), clientY: LARGE.height - 1 };
    fireEvent.pointerMove(grid(), edge);
    for (let step = 0; step < 100; step += 1) act(() => frame(0));
    // 100 frames of at most 28 pixels are 10 rows.
    expect(grid().scrollTop).toBeGreaterThan(9 * ROW_HEIGHT);
    settle();
    fireEvent.pointerUp(grid(), edge);
    settle();
    const place = Number(/^Page (\d+), was 1$/.exec(focusedName() ?? "")?.[1]);
    expect(place).toBeGreaterThan(80);
    expect(changes()).toBe("1 change waits");
  });
});

describe("the active page", () => {
  it("starts at the page of the workspace and gives the page of the work back", () => {
    showOrganize(fakePdf(1000).pdf, 499);
    settle();
    expect(focusedName()).toBe("Page 500");
    press("ArrowRight");
    expect(activePage()).toBe("501");
    press("ArrowRight", { ctrlKey: true });
    expect(activePage()).toBe("501");
    fireEvent.click(button("last page of the workspace"));
    settle();
    expect(focusedName()).toBe("Page 1000");
  });
});

describe("Undo", () => {
  it("takes one step back, also after the view is gone", async () => {
    const user = userEvent.setup();
    const { pdf } = fakePdf(4);
    const { unmount } = showOrganize(pdf);
    await user.click(button("Reverse order"));
    expect(historyStore.getState().byDoc[DOC]?.undo.at(-1)?.label).toBe("organize");
    expect(cardNames()[0]).toBe("Page 1, was 4");
    unmount();
    undo();
    showOrganize(pdf);
    expect(cardNames()).toEqual(["Page 1", "Page 2", "Page 3", "Page 4"]);
  });

  // The workspace loads the file again when the user comes back to a tab.
  it("keeps the plan when the same file is loaded again", () => {
    const { unmount } = showOrganize(fakePdf(4).pdf);
    fireEvent.click(cards()[0]);
    fireEvent.click(button("Rotate right"));
    unmount();
    showOrganize(fakePdf(4).pdf);
    expect(cardNames()[0]).toBe("Page 1, Turned right");
    undo();
    expect(changes()).toBe("No changes");
  });
});
