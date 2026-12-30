// Plan 177 A6, controller call 22: where a new step goes. Oracle: the brief,
// "to the right of the last one (the selected one, else the one most to the
// right), on its line, with no overlap with another node".
import { describe, expect, it } from "vitest";
import { NODE_HEIGHT, NODE_WIDTH, newNodePlace, placesLeftToRight } from "../canvasLayout";

const node = (id: string, x: number, y: number) => ({ id, position: { x, y } });

describe("newNodePlace", () => {
  it("puts the first step at the start", () => {
    expect(newNodePlace([], null)).toEqual({ x: 0, y: 0 });
  });

  it("puts a step on the line of the selected one, right of it", () => {
    const place = newNodePlace([node("a", 10, 40), node("b", 900, 300)], "a");

    expect(place.y).toBe(40);
    expect(place.x).toBeGreaterThan(10 + NODE_WIDTH);
    expect(place.x).toBeLessThan(900);
  });

  it("takes the step most to the right when none is selected", () => {
    const place = newNodePlace([node("a", 900, 300), node("b", 10, 40)], null);

    expect(place.y).toBe(300);
    expect(place.x).toBeGreaterThan(900 + NODE_WIDTH);
  });

  it("goes past a step that is in the way, also a little higher or lower", () => {
    const [first, second] = [node("a", 0, 0), node("b", NODE_WIDTH + 30, NODE_HEIGHT - 1)];

    expect(newNodePlace([first, second], "a").x).toBeGreaterThan(second.position.x + NODE_WIDTH);
  });

  it("has a place for 30 steps with no overlap", () => {
    const nodes: ReturnType<typeof node>[] = [];
    for (let index = 0; index < 30; index += 1) {
      const place = newNodePlace(nodes, index % 3 === 0 ? "s0" : null);
      nodes.push(node(`s${index}`, place.x, place.y));
    }
    const lefts = nodes.map(({ position }) => position.x).sort((a, b) => a - b);

    expect(nodes.every(({ position }) => position.y === 0)).toBe(true);
    expect(lefts.slice(1).every((left, index) => left >= lefts[index] + NODE_WIDTH)).toBe(true);
  });
});

describe("placesLeftToRight", () => {
  const edge = (source: string, target: string) => ({ source, target });
  const columnsOf = (ids: string[], edges: ReturnType<typeof edge>[]) => {
    const places = placesLeftToRight(
      ids.map((id) => node(id, 7, 7)),
      edges
    );
    return ids.map((id) => places.get(id)!);
  };

  it("puts each step right of the one before it, on one line, in any order of the list", () => {
    const [last, first, middle] = columnsOf(
      ["last", "first", "middle"],
      [edge("middle", "last"), edge("first", "middle")]
    );

    expect([first.y, middle.y, last.y]).toEqual([0, 0, 0]);
    expect(middle.x).toBeGreaterThan(first.x + NODE_WIDTH);
    expect(last.x).toBeGreaterThan(middle.x + NODE_WIDTH);
  });

  it("puts two flows that are not connected below each other", () => {
    const [a, , c] = columnsOf(["a", "b", "c", "d"], [edge("a", "b"), edge("c", "d")]);

    expect(a.x).toBe(c.x);
    expect(c.y).toBeGreaterThan(a.y + NODE_HEIGHT);
  });

  it("ends for steps in a circle", () => {
    expect(columnsOf(["a", "b"], [edge("a", "b"), edge("b", "a")])).toHaveLength(2);
  });
});
