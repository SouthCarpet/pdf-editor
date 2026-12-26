// The text controls of the panel and of the bar (plan 177 A4, steps 3 and 4):
// the face that goes with a family, Bold and Italic, the alignment, and the
// note about characters that the font does not have. Two Tauri commands are
// stubs; the rest is real.
import { useState } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Annotation, TextStyle } from "@/bindings";
import i18n from "@/i18n";

const { listFontsCmd, missingCharactersCmd } = vi.hoisted(() => ({
  listFontsCmd: vi.fn(),
  missingCharactersCmd: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: { listFontsCmd, missingCharactersCmd } }));

import { useFontList } from "@/lib/fontList";
import { useAnnotations } from "@/stores/annotationsStore";
import { historyStore } from "@/stores/historyStore";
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

// Plan 177 A4, fix round 1, M1: an item made before keeps its Standard 14
// Symbol, though no list offers that face any more.
describe("an item with the Standard 14 Symbol", () => {
  const SYMBOL: TextStyle = { ...HELVETICA, font_family: "Symbol", font_postscript_name: "Symbol" };

  it("keeps the face when size, colour or alignment changes, and has no Bold or Italic", async () => {
    listFontsCmd.mockResolvedValue({
      status: "ok",
      data: {
        fonts: [
          systemFont("Symbol", { postscript_name: "Symbol", is_standard_14: true, names_itself: false }),
          systemFont("Symbol", { postscript_name: "SymbolMT", names_itself: false }),
        ],
        hidden_families: 0,
      },
    });
    render(<Owner start={SYMBOL} />);
    await waitFor(() => expect(button("Bold")).toHaveAttribute("title", "Symbol has no bold style"));
    expect(button("Bold")).toBeDisabled();
    expect(button("Italic")).toBeDisabled();
    expect(button("Italic")).toHaveAttribute("title", "Symbol has no italic style");

    await userEvent.click(button("Right"));
    expect(lastStyle()).toEqual({ ...SYMBOL, align: "right" });
    const size = screen.getByRole("textbox", { name: "Font size" });
    await userEvent.clear(size);
    await userEvent.type(size, "20{Enter}");
    expect(lastStyle()).toEqual({ ...SYMBOL, align: "right", size_pt: 20 });
    await userEvent.click(button("Pick Text colour"));
    await userEvent.click(screen.getByRole("button", { name: "Use #dc2626" }));
    const color = [220 / 255, 38 / 255, 38 / 255];
    expect(lastStyle()).toEqual({ ...SYMBOL, align: "right", size_pt: 20, color });
  });
});

// Plan 177 A4, fix round 1, M2: the colour panel as the user has it, over the
// real store and its history. Oracle: a gesture with no change is no step.
// The wheel gets a box of 200 x 200 pixels: red is at its top.
describe("Undo after a press in the colour panel", () => {
  const DOC = "A:\\docs\\letter.pdf";
  const RED: TextStyle["color"] = [1, 0, 0];
  let id = "";

  const item = () =>
    useAnnotations.getState().byDoc[DOC].find((a) => a.__clientId === id) as unknown as { style: TextStyle };
  const steps = () => historyStore.getState().byDoc[DOC].undo.length;
  const redoSteps = () => historyStore.getState().byDoc[DOC].redo.length;
  const undo = () => historyStore.getState().undo(DOC);

  function StoreOwner() {
    const style = useAnnotations(() => item().style);
    return (
      <TextStyleControls style={style} text="" onChange={(next) => useAnnotations.getState().update(DOC, id, { style: next })} />
    );
  }

  /** Opens the panel of an item with this colour. It has one step to redo. */
  async function openPanel(color: TextStyle["color"]) {
    useAnnotations.setState({ byDoc: {} });
    historyStore.setState({ byDoc: {} });
    id = useAnnotations.getState().add(DOC, {
      type: "free_text", page: 0, rect: [100, 700, 250, 724], contents: "Peter",
      style: { ...HELVETICA, color },
      background_fill: null, border_color: [0, 0, 0], border_width: 0, auto_resize: false,
    } as Annotation);
    useAnnotations.getState().update(DOC, id, { style: { ...HELVETICA, color, bold: true } });
    undo();
    render(<StoreOwner />);
    await userEvent.click(button("Pick Text colour"));
    const wheel = screen.getByRole("slider", { name: "Hue and saturation" });
    vi.spyOn(wheel, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 200, 200));
    return wheel;
  }

  const press = (wheel: HTMLElement, clientX: number, clientY: number) =>
    fireEvent.pointerDown(wheel, { clientX, clientY, button: 0, pointerId: 1 });
  const release = (wheel: HTMLElement) => fireEvent.pointerUp(wheel);

  it("makes no step for a press on the quick colour that is current, and keeps Redo", async () => {
    await openPanel([220 / 255, 38 / 255, 38 / 255]);
    const before = steps();
    await userEvent.click(button("Use #dc2626"));
    expect(steps()).toBe(before);
    expect(redoSteps()).toBe(1);
  });

  it("makes no step for a press on the current point of the wheel, and keeps Redo", async () => {
    const wheel = await openPanel(RED);
    const before = steps();
    press(wheel, 100, 0);
    release(wheel);
    expect(steps()).toBe(before);
    expect(redoSteps()).toBe(1);
  });

  it("makes one step of a drag that starts on the current point, back to the colour before it", async () => {
    const wheel = await openPanel(RED);
    const before = steps();
    press(wheel, 100, 0);
    fireEvent.pointerMove(wheel, { clientX: 200, clientY: 100 });
    fireEvent.pointerMove(wheel, { clientX: 100, clientY: 200 });
    release(wheel);
    expect(item().style.color).toEqual([0, 1, 1]);
    expect(steps()).toBe(before + 1);
    undo();
    expect(item().style.color).toEqual(RED);
  });

  it("adds no step when a new colour is pressed again and again", async () => {
    const wheel = await openPanel(RED);
    const before = steps();
    for (let times = 0; times < 3; times += 1) {
      press(wheel, 100, 200);
      release(wheel);
    }
    expect(steps()).toBe(before + 1);
    undo();
    expect(item().style.color).toEqual(RED);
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
