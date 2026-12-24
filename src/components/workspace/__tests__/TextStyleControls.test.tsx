// The text controls of the panel and of the bar (plan 177 A4, steps 3 and 4):
// the face that goes with a family, Bold and Italic, the alignment, and the
// note about characters that the font does not have. Two Tauri commands are
// stubs; the rest is real.
import { useState } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { TextStyle } from "@/bindings";
import i18n from "@/i18n";

const { listFontsCmd, missingCharactersCmd } = vi.hoisted(() => ({
  listFontsCmd: vi.fn(),
  missingCharactersCmd: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: { listFontsCmd, missingCharactersCmd } }));

import { useFontList } from "@/lib/fontList";
import { stubResizeObserver } from "@/test/resizeObserver";
import { systemFont } from "@/test/systemFont";
import { TextStyleControls } from "../TextStyleControls";

const HELVETICA: TextStyle = {
  font_family: "Helvetica",
  font_postscript_name: "Helvetica",
  size_pt: 14,
  bold: false,
  italic: false,
  underline: false,
  strikethrough: false,
  color: [0, 0, 0],
  background: null,
  align: "left",
  vertical_align: "top",
  letter_spacing: 0,
  line_height_multiplier: 1.2,
};
const IMPACT: TextStyle = { ...HELVETICA, font_family: "Impact", font_postscript_name: "Impact" };

const LIST = {
  status: "ok",
  data: {
    fonts: [
      systemFont("Arial", { postscript_name: "ArialMT" }),
      systemFont("Arial", { postscript_name: "Arial-BoldMT", weight: 700 }),
      systemFont("Arial", { postscript_name: "Arial-ItalicMT", italic: true }),
      systemFont("Impact", { postscript_name: "Impact" }),
      systemFont("Helvetica", { postscript_name: "Helvetica", is_standard_14: true }),
      systemFont("Helvetica", { postscript_name: "Helvetica-Bold", weight: 700, is_standard_14: true }),
      systemFont("Helvetica", { postscript_name: "Helvetica-Oblique", italic: true, is_standard_14: true }),
    ],
    hidden_families: 0,
  },
};

const onChange = vi.fn<(style: TextStyle) => void>();

function Owner({ start, text = "Peter" }: { start: TextStyle; text?: string }) {
  const [style, setStyle] = useState(start);
  return (
    <TextStyleControls
      style={style}
      text={text}
      onChange={(next) => {
        onChange(next);
        setStyle(next);
      }}
    />
  );
}

const button = (name: string) => screen.getByRole("button", { name });
const lastStyle = () => onChange.mock.lastCall![0];

async function chooseFamily(current: string, next: string) {
  await userEvent.click(button(`Font: ${current}`));
  await userEvent.click((await screen.findAllByRole("option", { name: next }))[0]);
}

beforeEach(async () => {
  stubResizeObserver();
  localStorage.clear();
  onChange.mockReset();
  useFontList.setState(useFontList.getInitialState(), true);
  listFontsCmd.mockReset().mockResolvedValue(LIST);
  missingCharactersCmd.mockReset().mockResolvedValue({ status: "ok", data: [] });
  await i18n.changeLanguage("en-GB");
});

afterEach(() => vi.unstubAllGlobals());

describe("the font", () => {
  it("writes the family and the name of its face", async () => {
    render(<Owner start={HELVETICA} />);
    await chooseFamily("Helvetica", "Arial");
    expect(lastStyle()).toEqual({ ...HELVETICA, font_family: "Arial", font_postscript_name: "ArialMT" });
  });

  it("keeps Bold when the new family has a bold face", async () => {
    render(<Owner start={{ ...HELVETICA, font_postscript_name: "Helvetica-Bold", bold: true }} />);
    await chooseFamily("Helvetica", "Arial");
    expect(lastStyle()).toMatchObject({ font_postscript_name: "Arial-BoldMT", bold: true });
  });

  it("turns Bold off when the new family has no bold face", async () => {
    render(<Owner start={{ ...HELVETICA, font_postscript_name: "Helvetica-Bold", bold: true }} />);
    await chooseFamily("Helvetica", "Impact");
    expect(lastStyle()).toMatchObject({ font_postscript_name: "Impact", bold: false });
  });

  it("applies a basic font that was chosen while the list was still loading", async () => {
    let finish = (_list: typeof LIST) => {};
    listFontsCmd.mockReturnValue(new Promise((done) => (finish = done)));
    render(<Owner start={HELVETICA} />);
    await chooseFamily("Helvetica", "Arial");
    expect(onChange).not.toHaveBeenCalled();
    finish(LIST);
    await waitFor(() => expect(lastStyle().font_postscript_name).toBe("ArialMT"));
  });
});

describe("Bold and Italic", () => {
  it("changes the face with the style", async () => {
    render(<Owner start={HELVETICA} />);
    await userEvent.click(button("Bold"));
    expect(lastStyle()).toMatchObject({ bold: true, font_postscript_name: "Helvetica-Bold" });
    expect(button("Bold")).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(button("Bold"));
    expect(lastStyle()).toMatchObject({ bold: false, font_postscript_name: "Helvetica" });
    await userEvent.click(button("Italic"));
    expect(lastStyle()).toMatchObject({ italic: true, font_postscript_name: "Helvetica-Oblique" });
  });

  it("bold_is_disabled_with_a_reason_when_the_font_has_no_bold_face", async () => {
    render(<Owner start={IMPACT} />);
    await waitFor(() => expect(button("Bold")).toHaveAttribute("title", "Impact has no bold style"));
    expect(button("Bold")).toBeDisabled();
    expect(button("Italic")).toBeDisabled();
    expect(button("Italic")).toHaveAttribute("title", "Impact has no italic style");
    expect(button("Underline")).toBeEnabled();
  });
});

describe("the alignment", () => {
  it("alignment_buttons_have_names", () => {
    render(<Owner start={HELVETICA} />);
    const names = (group: string) =>
      [...screen.getByRole("group", { name: group }).querySelectorAll("button")].map(
        (b) => `${b.getAttribute("aria-label")}: ${b.title}`,
      );
    expect(names("Horizontal alignment")).toEqual(["Left: Align left", "Centre: Align centre", "Right: Align right"]);
    expect(names("Vertical alignment")).toEqual([
      "Top: Align to the top",
      "Middle: Align vertically in the middle",
      "Bottom: Align to the bottom",
    ]);
  });

  it("sets each direction and shows it as pressed", async () => {
    render(<Owner start={HELVETICA} />);
    await userEvent.click(button("Right"));
    await userEvent.click(button("Bottom"));
    expect(lastStyle()).toMatchObject({ align: "right", vertical_align: "bottom" });
    expect(button("Right")).toHaveAttribute("aria-pressed", "true");
    expect(button("Left")).toHaveAttribute("aria-pressed", "false");
  });

  it("keeps the alignment of an item that is justified until the user picks one", async () => {
    render(<Owner start={{ ...HELVETICA, align: "justify" }} />);
    for (const name of ["Left", "Centre", "Right"]) expect(button(name)).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(button("Bold"));
    expect(lastStyle().align).toBe("justify");
  });
});

describe("n4 the note about characters", () => {
  it("n4_no_note_when_the_font_has_every_character", async () => {
    render(<Owner start={HELVETICA} text="Žltý kôň" />);
    await waitFor(() => expect(missingCharactersCmd).toHaveBeenCalledWith("Helvetica", "Žltý kôň"));
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("n4_names_the_characters_that_the_font_lacks", async () => {
    missingCharactersCmd.mockResolvedValue({ status: "ok", data: ["ľ", "ô"] });
    render(<Owner start={IMPACT} text="Žltý kôň, ľan" />);
    expect(await screen.findByRole("status")).toHaveTextContent("Impact does not have these characters: ľ ô.");
  });

  it("shows the code of a character that has no picture", async () => {
    missingCharactersCmd.mockResolvedValue({ status: "ok", data: ["\u00a0", "\u200b"] });
    render(<Owner start={IMPACT} />);
    expect(await screen.findByRole("status")).toHaveTextContent("U+00A0 U+200B");
  });

  it("names a font that is not on this PC before the save", async () => {
    missingCharactersCmd.mockResolvedValue({
      status: "error",
      error: { key: "font_not_available", data: { font: "Gone-Regular" } },
    });
    render(<Owner start={{ ...HELVETICA, font_family: "Gone", font_postscript_name: "Gone-Regular" }} />);
    expect(await screen.findByRole("status")).toHaveTextContent("The font Gone-Regular is not on this PC");
    expect(button("Font: Gone")).toBeInTheDocument();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("takes the note away with the font, before the answer for the new font", async () => {
    missingCharactersCmd.mockImplementation((font: string) =>
      font === "Impact" ? Promise.resolve({ status: "ok", data: ["ľ"] }) : new Promise(() => {}),
    );
    render(<Owner start={IMPACT} text="ľan" />);
    await screen.findByRole("status");
    await chooseFamily("Impact", "Arial");
    expect(button("Font: Arial")).toBeInTheDocument();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("drops a late answer for the font from before", async () => {
    let answerLate = (_answer: unknown) => {};
    missingCharactersCmd.mockImplementation((font: string) =>
      font === "Impact" ? new Promise((done) => (answerLate = done)) : Promise.resolve({ status: "ok", data: [] }),
    );
    render(<Owner start={IMPACT} text="ľan" />);
    await waitFor(() => expect(missingCharactersCmd).toHaveBeenCalledWith("Impact", "ľan"));
    await chooseFamily("Impact", "Arial");
    await waitFor(() => expect(missingCharactersCmd).toHaveBeenCalledWith("ArialMT", "ľan"));
    answerLate({ status: "ok", data: ["ľ"] });
    await Promise.resolve();
    expect(screen.queryByRole("status")).toBeNull();
  });
});
