// Plan 177 A6, controller calls 22 and 23: the size of a step on the canvas,
// the lowest zoom, and the place of a new step.

/** Two lines of text. The steps of a 1.1.0 preset can be only 56 px apart from
 * top to bottom, so a step is not higher than that. */
export const NODE_WIDTH = 208;
export const NODE_HEIGHT = 54;
export const NODE_TEXT_PX = 14;

/** At the lowest zoom the text of a step still has 12 px. */
export const LOWEST_ZOOM = 12 / NODE_TEXT_PX;

const GAP = 72;

interface PlacedNode {
  id: string;
  position: { x: number; y: number };
}

/** The place of a new step: on the line of the selected step, right of it, and
 * past each step that is in the way. With none selected it goes after the step
 * most to the right. */
export function newNodePlace(
  nodes: readonly PlacedNode[],
  selectedId: string | null
): { x: number; y: number } {
  if (nodes.length === 0) return { x: 0, y: 0 };
  const mostRight = nodes.reduce((best, node) => (node.position.x > best.position.x ? node : best));
  const last = nodes.find((node) => node.id === selectedId) ?? mostRight;
  const { y } = last.position;
  const onLine = nodes
    .filter((node) => Math.abs(node.position.y - y) < NODE_HEIGHT)
    .map((node) => node.position.x)
    .sort((a, b) => a - b);
  let x = last.position.x + NODE_WIDTH + GAP;
  for (const other of onLine) {
    if (Math.abs(other - x) < NODE_WIDTH) x = other + NODE_WIDTH + GAP;
  }
  return { x, y };
}

/** The places for "Arrange left to right": each step stands one column after
 * the steps that lead to it. Steps of one column stand below each other. */
export function placesLeftToRight(
  nodes: readonly PlacedNode[],
  edges: readonly { source: string; target: string }[]
): Map<string, { x: number; y: number }> {
  const columns = new Map(nodes.map((node) => [node.id, 0]));
  const columnOf = (id: string) => columns.get(id) ?? 0;
  // The longest way has fewer connections than steps, so a circle ends too.
  for (let pass = 1; pass < nodes.length; pass += 1) {
    for (const { source, target } of edges) {
      columns.set(target, Math.max(columnOf(target), columnOf(source) + 1));
    }
  }
  const rows = new Map<number, number>();
  return new Map(
    nodes.map(({ id }) => {
      const column = columnOf(id);
      const row = rows.get(column) ?? 0;
      rows.set(column, row + 1);
      return [id, { x: column * (NODE_WIDTH + GAP), y: row * (NODE_HEIGHT + GAP) }];
    })
  );
}
