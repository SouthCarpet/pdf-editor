// The font list (plan 177 A4, step 5): which families it holds, in which
// order, and what it shows while it loads and after a failure. The list
// command is a stub; the store, the counts and the keys are the real ones.
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SystemFont } from "@/bindings";
import "@/i18n";

const { listFontsCmd } = vi.hoisted(() => ({ listFontsCmd: vi.fn() }));
vi.mock("@/bindings", () => ({ commands: { listFontsCmd } }));

import { useFontList } from "@/lib/fontList";
import { stubResizeObserver } from "@/test/resizeObserver";
import { systemFont } from "@/test/systemFont";
import { FontPicker } from "../font-picker";

const answer = (fonts: SystemFont[], hidden = 0) => ({ status: "ok", data: { fonts, hidden_families: hidden } });

const FONTS = [
  systemFont("Helvetica", { is_standard_14: true, postscript_name: "Helvetica" }),
  systemFont("Symbol", { is_standard_14: true, names_itself: false }),
  ...["Arial", "Bahnschrift", "Calibri", "Courier New", "Georgia", "Segoe UI", "Times New Roman"].map((family) =>
    systemFont(family),
  ),
  systemFont("Wingdings", { names_itself: false }),
];

const numbered = (count: number) =>
  Array.from({ length: count }, (_, at) => systemFont(`Family ${String(at).padStart(3, "0")}`));

async function openList(family = "Arial", onChoose: (family: string) => void = vi.fn()) {
  render(<FontPicker family={family} onChoose={onChoose} />);
  await userEvent.click(screen.getByRole("button", { name: `Font: ${family}` }));
  return screen.findByRole("combobox", { name: "Search fonts…" });
}

/** The rows of the list from the top, with its headings. */
const rowTexts = () =>
  [...screen.getByRole("listbox").querySelectorAll('[role="option"], .k-label')].map((row) => row.textContent);

const activeName = () => {
  const id = screen.getByRole("combobox").getAttribute("aria-activedescendant");
  return document.getElementById(id ?? "")?.textContent;
};

beforeEach(async () => {
  stubResizeObserver();
  localStorage.clear();
  useFontList.setState(useFontList.getInitialState(), true);
  listFontsCmd.mockReset().mockResolvedValue(answer(FONTS));
  await useFontList.getState().load();
});

afterEach(() => vi.unstubAllGlobals());

describe("the rows", () => {
  it("shows the five basic fonts first and then every family by name", async () => {
    await openList();
    expect(rowTexts()).toEqual([
      "Often used",
      "Arial",
      "Times New Roman",
      "Calibri",
      "Segoe UI",
      "Courier New",
      "All fonts",
      "Arial",
      "Bahnschrift",
      "Calibri",
      "Courier New",
      "Georgia",
      "Helvetica",
      "Segoe UI",
      "Times New Roman",
      "Wingdings",
    ]);
  });

  it("draws a family in its own font, but a font without letters in the font of the app", async () => {
    await openList();
    const text = (name: string) => within(screen.getAllByRole("option", { name }).at(-1)!).getByText(name);
    expect(text("Georgia").style.fontFamily).toBe('"Georgia", sans-serif');
    expect(text("Wingdings").style.fontFamily).toBe("");
  });

  it("font_list_draws_only_visible_rows", async () => {
    listFontsCmd.mockResolvedValue(answer(numbered(500)));
    await openList("Family 000");
    const options = await screen.findAllByRole("option");
    expect(options.length).toBeLessThan(30);
    expect(options[0]).toHaveAttribute("aria-setsize", "500");
  });

  it("opens with the current family and the five most used ones in view", async () => {
    listFontsCmd.mockResolvedValue(answer([...FONTS, ...numbered(500)]));
    await useFontList.getState().load();
    await openList("Family 321");
    expect(rowTexts().slice(0, 8)).toEqual([
      "Family 321",
      "Often used",
      "Arial",
      "Times New Roman",
      "Calibri",
      "Segoe UI",
      "Courier New",
      "All fonts",
    ]);
    expect(activeName()).toBe("Family 321");
    expect(screen.getByRole("listbox").scrollTop).toBe(0);
  });

  it("opens at the current family in a long list without a top group", async () => {
    listFontsCmd.mockResolvedValue(answer(numbered(500)));
    await useFontList.getState().load();
    await openList("Family 321");
    expect(screen.getByRole("option", { name: "Family 321" })).toHaveAttribute("aria-selected", "true");
    expect(activeName()).toBe("Family 321");
  });
});

describe("the choice", () => {
  it("counts a font once when the user picks it, and not when the list opens", async () => {
    const onChoose = vi.fn();
    await openList("Arial", onChoose);
    expect(localStorage.getItem("pdf-editor.fontUses")).toBeNull();

    await userEvent.click(screen.getByRole("option", { name: "Georgia" }));
    expect(onChoose).toHaveBeenCalledExactlyOnceWith("Georgia");
    expect(localStorage.getItem("pdf-editor.fontUses")).toBe('{"Georgia":1}');
    await waitFor(() => expect(screen.queryByRole("listbox")).toBeNull());

    await userEvent.click(screen.getByRole("button", { name: "Font: Arial" }));
    expect(rowTexts().slice(0, 3)).toEqual(["Often used", "Georgia", "Arial"]);
  });

  it("fills the group with basic fonts when the stored counts are broken", async () => {
    localStorage.setItem("pdf-editor.fontUses", "{broken");
    await openList();
    expect(rowTexts().slice(0, 3)).toEqual(["Often used", "Arial", "Times New Roman"]);
  });
});

describe("the keyboard", () => {
  it("has the focus in the search field and moves with the arrow keys, Home and End", async () => {
    const search = await openList();
    expect(search).toHaveFocus();
    expect(activeName()).toBe("Arial");
    await userEvent.keyboard("{ArrowDown}");
    expect(activeName()).toBe("Times New Roman");
    await userEvent.keyboard("{End}");
    expect(activeName()).toBe("Wingdings");
    await userEvent.keyboard("{ArrowDown}");
    expect(activeName()).toBe("Wingdings");
    await userEvent.keyboard("{Home}{ArrowUp}");
    expect(activeName()).toBe("Arial");
  });

  it("chooses the active family with Enter and gives the focus back", async () => {
    const onChoose = vi.fn();
    await openList("Arial", onChoose);
    await userEvent.keyboard("{ArrowDown}{ArrowDown}{Enter}");
    expect(onChoose).toHaveBeenCalledExactlyOnceWith("Calibri");
    await waitFor(() => expect(screen.getByRole("button", { name: "Font: Arial" })).toHaveFocus());
  });

  it("finds a family by a part of its name and chooses the first one with Enter", async () => {
    const onChoose = vi.fn();
    await openList("Arial", onChoose);
    await userEvent.keyboard("NEW");
    expect(rowTexts()).toEqual(["Courier New", "Times New Roman"]);
    await userEvent.keyboard("{Enter}");
    expect(onChoose).toHaveBeenCalledExactlyOnceWith("Courier New");
  });

  it("says that no font has the name, and Enter then chooses nothing", async () => {
    const onChoose = vi.fn();
    await openList("Arial", onChoose);
    await userEvent.keyboard("xyz{Enter}");
    expect(screen.getByText("No font has this name.")).toBeInTheDocument();
    expect(onChoose).not.toHaveBeenCalled();
  });
});

describe("a list that is not there", () => {
  it("shows the five fonts at once while the list still loads", async () => {
    useFontList.setState(useFontList.getInitialState(), true);
    let finish = (_list: ReturnType<typeof answer>) => {};
    listFontsCmd.mockReturnValue(new Promise((done) => (finish = done)));
    await openList("Helvetica");
    expect(rowTexts().slice(0, 8)).toEqual([
      "Helvetica",
      "Often used",
      "Arial",
      "Times New Roman",
      "Calibri",
      "Segoe UI",
      "Courier New",
      "All fonts",
    ]);
    expect(screen.getByRole("status")).toHaveTextContent("Loading the installed fonts…");

    finish(answer(FONTS));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
  });

  it("keeps the three standard fonts after a failure, tells the reason, and Try again loads the list", async () => {
    useFontList.setState(useFontList.getInitialState(), true);
    listFontsCmd.mockRejectedValueOnce(new Error("no backend"));
    await openList("Helvetica");
    expect(await screen.findByText(/The installed fonts could not be read/)).toBeInTheDocument();
    expect(rowTexts()).toEqual(["Courier", "Helvetica", "Times"]);

    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("option", { name: "Bahnschrift" })).toBeInTheDocument();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("n1_the_line_counts_the_families_that_are_not_shown", async () => {
    listFontsCmd.mockResolvedValue(answer(FONTS, 14));
    await openList();
    expect(await screen.findByRole("status")).toHaveTextContent("14 installed fonts are not shown.");
  });
});
