// Plan 177 A4 part S: a move or a resize of a new shape is one step of Undo.
// Oracle: the plan ("update accepts these kinds; one drag is one undo step").
import { beforeEach, describe, expect, it } from "vitest";
import type { EditableAnnotationPatch } from "@/stores/annotationHistory";
import { useAnnotations } from "@/stores/annotationsStore";
import { historyStore } from "@/stores/historyStore";
import { shape } from "@/test/shapeFixtures";

const DOC = "shapes.pdf";
const items = () => useAnnotations.getState().byDoc[DOC];
const labels = () => historyStore.getState().byDoc[DOC].undo.map((entry) => entry.label);

const MOVES: [ReturnType<typeof shape>["type"], EditableAnnotationPatch][] = [
  ["highlight", { quads: [[210, 340, 330, 340, 210, 300, 330, 300], [210, 280, 270, 280, 210, 260, 270, 260]] }],
  ["note", { x: 210, y: 300 }],
  ["square", { rect: [210, 300, 330, 340] }],
  ["circle", { rect: [210, 300, 330, 340] }],
  ["line", { from: [210, 300], to: [330, 340] }],
  ["ink", { lines: [[[210, 300], [270, 340], [330, 310]], [[220, 320], [240, 330]]] }],
];

beforeEach(() => {
  useAnnotations.setState({ byDoc: {} });
  historyStore.setState({ byDoc: {} });
});

describe("a change of a new shape", () => {
  it.each(MOVES)("a move of a %s is one step, and Undo and Redo work", (kind, place) => {
    const before = shape(kind);
    useAnnotations.setState({ byDoc: { [DOC]: [before] } });
    useAnnotations.getState().update(DOC, kind, place);
    expect(items()).toEqual([{ ...before, ...place }]);
    expect(labels()).toEqual(["move"]);

    historyStore.getState().undo(DOC);
    expect(items()).toEqual([before]);
    historyStore.getState().redo(DOC);
    expect(items()).toEqual([{ ...before, ...place }]);
  });

  it.each([
    ["square", { rect: [200, 300, 350, 340] }],
    ["line", { to: [330, 350] }],
    ["highlight", { quads: [[200, 340, 440, 340, 200, 300, 440, 300]] }],
  ] as [ReturnType<typeof shape>["type"], EditableAnnotationPatch][])("a new size of a %s has the name resize", (kind, place) => {
    useAnnotations.setState({ byDoc: { [DOC]: [shape(kind)] } });
    useAnnotations.getState().update(DOC, kind, place);
    expect(labels()).toEqual(["resize"]);
  });

  it("a move that comes from pixels keeps the name move", () => {
    useAnnotations.setState({ byDoc: { [DOC]: [shape("square")] } });
    // The size differs by the rounding of the conversion.
    useAnnotations.getState().update(DOC, "square", { rect: [210.1, 300, 330.1000000001, 340] });
    expect(labels()).toEqual(["move"]);
  });

  it("two moves are two steps", () => {
    useAnnotations.setState({ byDoc: { [DOC]: [shape("note")] } });
    useAnnotations.getState().update(DOC, "note", { x: 210, y: 300 });
    useAnnotations.getState().update(DOC, "note", { x: 220, y: 300 });
    expect(labels()).toEqual(["move", "move"]);
  });
});
