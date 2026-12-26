// The Undo steps of a style change (plan 177 A4, controller call 10, N5). A
// drag over the colour wheel is one step; two changes with a pause are two.
// The gesture and the store are the real ones, the clock is a fake one.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Annotation, TextStyle } from "@/bindings";
import { beginGesture } from "@/lib/gesture";
import { shape } from "@/test/shapeFixtures";
import { TEXT_EDIT_COALESCE_MS, type EditableAnnotationPatch } from "../annotationHistory";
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

// Plan 177 A4, fix round 1, M2. Oracle: "a gesture with no change is no step".
// A colour is equal when its HEX is equal, all other values exactly.
describe("an update that changes nothing", () => {
  const steps = () => historyStore.getState().byDoc[DOC].undo.length;
  const redoSteps = () => historyStore.getState().byDoc[DOC].redo.length;
  const update = (id: string, patch: EditableAnnotationPatch) => useAnnotations.getState().update(DOC, id, patch);

  /** An item with one Redo step, to see that nothing loses it. */
  function withRedo(annotation: Annotation): string {
    const id = useAnnotations.getState().add(DOC, annotation);
    useAnnotations.getState().add(DOC, annotation);
    undo();
    return id;
  }

  const SQUARE = shape("square", { fill_color: [1, 1, 0, 1] });
  const STAMP: Annotation = { type: "stamp", page: 0, rect: [100, 100, 200, 140], image_path: "a.png", rotation: 0, scale: 1, opacity: null };
  const FIELD: Annotation = {
    type: "form_field", page: 0, rect: [100, 650, 240, 672], name: "Meno", kind: "text", multiline: false, font_size: 0,
  };

  it.each([
    ["the same style", ITEM, { style: { ...ITEM.style } }],
    ["a colour with the same HEX", ITEM, { style: { ...ITEM.style, color: [0.001, 0, 0] } }],
    ["the same text", ITEM, { contents: "Peter" }],
    ["the same place", ITEM, { rect: [100, 700, 250, 724] }],
    ["the same fill, with the same HEX", SQUARE, { fill_color: [0.999, 1, 0, 1] }],
    ["the same stamp place", STAMP, { rect: [100, 100, 200, 140] }],
    ["the same name of an own field", FIELD, { name: "Meno", multiline: false }],
  ] as [string, Annotation, EditableAnnotationPatch][])("is no step for %s, and Redo stays", (_name, annotation, patch) => {
    const id = withRedo(annotation);
    const list = useAnnotations.getState().byDoc[DOC];
    const before = steps();

    update(id, patch);

    expect(steps()).toBe(before);
    expect(redoSteps()).toBe(1);
    expect(useAnnotations.getState().byDoc[DOC]).toBe(list);
  });

  it.each([
    ["one value among many equal ones", { style: { ...ITEM.style, align: "center" } }],
    ["half a point of the size", { style: { ...ITEM.style, size_pt: 12.5 } }],
    ["the next HEX step of one colour channel", { style: { ...ITEM.style, color: [1 / 255, 0, 0] } }],
    ["a background where there was none", { style: { ...ITEM.style, background: [1, 1, 0, 1] } }],
    ["a move by a tenth of a point", { rect: [100.1, 700, 250.1, 724] }],
    ["a text with one more space", { contents: "Peter " }],
  ] as [string, EditableAnnotationPatch][])("is not the case for %s: one step", (_name, patch) => {
    const id = useAnnotations.getState().add(DOC, ITEM);
    const before = steps();
    update(id, patch);
    expect(steps()).toBe(before + 1);
  });

  it("is not the case for the opacity of a fill", () => {
    const square = shape("square", { fill_color: [1, 1, 0, 1] });
    const id = useAnnotations.getState().add(DOC, square);
    const before = steps();
    update(id, { fill_color: [1, 1, 0, 0.5] });
    expect(steps()).toBe(before + 1);
  });

  it("does not start a step for a press that changes nothing, so the drag after it is one step", () => {
    change({ color: RED });
    vi.advanceTimersByTime(TEXT_EDIT_COALESCE_MS + 1);
    const before = steps();

    beginGesture();
    change({ color: RED });
    change({ color: BLUE });
    change({ color: [0, 1, 0] });
    pointerUp();

    expect(steps()).toBe(before + 1);
    undo();
    expect(styleOf(item).color).toEqual(RED);
  });
});
