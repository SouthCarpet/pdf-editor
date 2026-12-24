// The Undo steps of a style change (plan 177 A4, controller call 10, N5). A
// drag over the colour wheel is one step; two changes with a pause are two.
// The gesture and the store are the real ones, the clock is a fake one.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Annotation, TextStyle } from "@/bindings";
import { beginGesture } from "@/lib/gesture";
import { TEXT_EDIT_COALESCE_MS } from "../annotationHistory";
import { useAnnotations } from "../annotationsStore";
import { historyStore } from "../historyStore";

type FreeText = Extract<Annotation, { type: "free_text" }>;

const DOC = "A:\\docs\\letter.pdf";
const BLACK: TextStyle["color"] = [0, 0, 0];
const RED: TextStyle["color"] = [1, 0, 0];
const BLUE: TextStyle["color"] = [0, 0, 1];

const ITEM: FreeText = {
  type: "free_text",
  page: 0,
  rect: [100, 700, 250, 724],
  contents: "Peter",
  style: {
    font_family: "Helvetica",
    font_postscript_name: "Helvetica",
    size_pt: 12,
    bold: false,
    italic: false,
    underline: false,
    strikethrough: false,
    color: BLACK,
    background: null,
    align: "left",
    vertical_align: "top",
    letter_spacing: 0,
    line_height_multiplier: 1.2,
  },
  background_fill: null,
  border_color: [0, 0, 0],
  border_width: 0,
  auto_resize: false,
};

let item: string;

function styleOf(clientId: string): TextStyle {
  const found = useAnnotations.getState().byDoc[DOC].find((a) => a.__clientId === clientId);
  return (found as unknown as FreeText).style;
}

function change(patch: Partial<TextStyle>, clientId = item) {
  useAnnotations.getState().update(DOC, clientId, { style: { ...styleOf(clientId), ...patch } });
}

const undo = () => historyStore.getState().undo(DOC);
const redo = () => historyStore.getState().redo(DOC);
const pointerUp = () => window.dispatchEvent(new Event("pointerup"));

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date("2026-12-24T10:00:00Z"));
  useAnnotations.setState({ byDoc: {} });
  historyStore.setState({ byDoc: {} });
  item = useAnnotations.getState().add(DOC, ITEM);
});

afterEach(() => {
  pointerUp();
  vi.useRealTimers();
});

describe("Undo of a style change", () => {
  it("n5_a_drag_over_50_colours_is_one_step", () => {
    beginGesture();
    for (let step = 1; step <= 50; step += 1) change({ color: [step / 50, 0, 0] });
    pointerUp();

    expect(styleOf(item).color).toEqual([1, 0, 0]);
    undo();
    expect(styleOf(item).color).toEqual(BLACK);
    redo();
    expect(styleOf(item).color).toEqual([1, 0, 0]);
  });

  it("n5_colour_then_pause_then_size_is_two_steps", () => {
    change({ color: RED });
    vi.advanceTimersByTime(TEXT_EDIT_COALESCE_MS + 1);
    change({ size_pt: 20 });

    undo();
    expect(styleOf(item)).toMatchObject({ size_pt: 12, color: RED });
    undo();
    expect(styleOf(item)).toMatchObject({ size_pt: 12, color: BLACK });
  });

  it("keeps colour and size apart without a pause", () => {
    change({ color: RED });
    change({ size_pt: 20 });
    undo();
    expect(styleOf(item)).toMatchObject({ size_pt: 12, color: RED });
  });

  it("keeps a drag as one step when the pointer rests for a minute", () => {
    beginGesture();
    change({ color: RED });
    vi.advanceTimersByTime(60_000);
    change({ color: BLUE });
    pointerUp();
    undo();
    expect(styleOf(item).color).toEqual(BLACK);
  });

  it("makes two steps of two quick drags", () => {
    beginGesture();
    change({ color: RED });
    pointerUp();
    beginGesture();
    change({ color: BLUE });
    pointerUp();
    undo();
    expect(styleOf(item).color).toEqual(RED);
  });

  it("joins quick size steps and splits them after a pause", () => {
    change({ size_pt: 13 });
    change({ size_pt: 14 });
    vi.advanceTimersByTime(TEXT_EDIT_COALESCE_MS + 1);
    change({ size_pt: 15 });
    undo();
    expect(styleOf(item).size_pt).toBe(14);
    undo();
    expect(styleOf(item).size_pt).toBe(12);
  });

  it("makes a step of each press of Bold", () => {
    change({ bold: true });
    change({ bold: false });
    undo();
    expect(styleOf(item).bold).toBe(true);
  });

  it("does not join the colours of two items", () => {
    const other = useAnnotations.getState().add(DOC, ITEM);
    change({ color: RED }, item);
    change({ color: BLUE }, other);
    undo();
    expect(styleOf(other).color).toEqual(BLACK);
    expect(styleOf(item).color).toEqual(RED);
  });
});
