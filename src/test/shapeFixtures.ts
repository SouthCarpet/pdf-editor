// One new item of each kind that the Annotations panel adds as a shape.
import type { ClientAnnotation } from "@/stores/annotationsStore";
import type { PendingShape, Shape } from "@/components/workspace/pendingShapeGeometry";

type Kind = PendingShape["type"];

const ITEMS: { [T in Kind]: Shape<T> } = {
  highlight: {
    type: "highlight",
    page: 0,
    quads: [
      [200, 340, 320, 340, 200, 300, 320, 300],
      [200, 280, 260, 280, 200, 260, 260, 260],
    ],
    color: [1, 0.8, 0],
    opacity: 0.5,
  },
  note: {
    type: "note",
    page: 0,
    x: 200,
    y: 300,
    contents: "note",
    icon: "comment",
    color: [1, 0.8, 0.2],
  },
  square: {
    type: "square",
    page: 0,
    rect: [200, 300, 320, 340],
    border_color: [1, 0, 0],
    border_width: 4,
    border_style: "solid",
    fill_color: null,
    corner_radius: 0,
  },
  circle: {
    type: "circle",
    page: 0,
    rect: [200, 300, 320, 340],
    border_color: [0, 0, 1],
    border_width: 4,
    border_style: "solid",
    fill_color: [0, 1, 0, 0.4],
  },
  line: {
    type: "line",
    page: 0,
    from: [200, 300],
    to: [320, 340],
    color: [0, 0.4, 0],
    width: 3,
    style: "solid",
    arrow_start: "none",
    arrow_end: "open_arrow",
  },
  ink: {
    type: "ink",
    page: 0,
    lines: [
      [
        [200, 300],
        [260, 340],
        [320, 310],
      ],
      [
        [210, 320],
        [230, 330],
      ],
    ],
    color: [0.2, 0, 0.4],
    width: 5,
    opacity: 0.5,
    smoothing: true,
  },
};

export const SHAPE_KINDS = Object.keys(ITEMS) as Kind[];

export function shape<T extends Kind>(
  kind: T,
  changes: Partial<Shape<T>> = {},
  clientId: string = kind,
): ClientAnnotation & Shape<T> {
  return { ...ITEMS[kind], ...changes, __clientId: clientId } as ClientAnnotation & Shape<T>;
}
