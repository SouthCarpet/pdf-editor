import { useEffect, useRef, useState, type PointerEvent, type RefObject } from "react";
import { landingAt, scrollStep, type Landing, type Point } from "./gridLayout";

/** A press moves this far before it is a drag and no click. */
const DRAG_START = 6;

interface Press {
  id: string;
  start: Point;
}

export interface GridDrag extends Landing {
  id: string;
  /** The pointer in the window. */
  at: Point;
}

interface GridDragOptions {
  grid: RefObject<HTMLDivElement | null>;
  columns: number;
  count: number;
  onDrop: (id: string, slot: number) => void;
}

/** Moves a card with the pointer. The window gives the drag events of HTML to
 * files from Windows (`dragDropEnabled`), so a grid cannot use them. The grid
 * holds the pointer, because the card can leave the page while it scrolls. */
export function useGridDrag({ grid, columns, count, onDrop }: GridDragOptions) {
  const press = useRef<Press | null>(null);
  const [drag, setDrag] = useState<GridDrag | null>(null);

  function dragAt(id: string, at: Point): GridDrag | null {
    const element = grid.current;
    if (!element) return null;
    const box = element.getBoundingClientRect();
    const point = { x: at.x - box.left, y: at.y - box.top + element.scrollTop };
    return { id, at, ...landingAt(point, element.clientWidth, columns, count) };
  }

  // The latest `dragAt` for the timer, which outlives a render.
  const latest = useRef(dragAt);
  useEffect(() => {
    latest.current = dragAt;
  });

  const isDragging = drag !== null;
  const pointer = useRef<Point>({ x: 0, y: 0 });
  useEffect(() => {
    if (!isDragging) return;
    let frame = requestAnimationFrame(function step() {
      frame = requestAnimationFrame(step);
      const element = grid.current;
      const held = press.current;
      if (!element || !held) return;
      const y = pointer.current.y - element.getBoundingClientRect().top;
      const distance = scrollStep(y, element.clientHeight);
      if (distance === 0) return;
      element.scrollTop += distance;
      setDrag(latest.current(held.id, pointer.current));
    });
    return () => cancelAnimationFrame(frame);
  }, [grid, isDragging]);

  function stop() {
    press.current = null;
    setDrag(null);
  }

  return {
    drag,
    /** For the pointer that goes down on a card. */
    onPressCard: (event: PointerEvent, id: string) => {
      if (event.button !== 0) return;
      press.current = { id, start: { x: event.clientX, y: event.clientY } };
    },
    gridProps: {
      onPointerMove: (event: PointerEvent<HTMLDivElement>) => {
        const held = press.current;
        if (held === null) return;
        // The button went up outside the grid, before the grid held the pointer.
        if (event.buttons === 0) return stop();
        const at = { x: event.clientX, y: event.clientY };
        pointer.current = at;
        const distance = Math.hypot(at.x - held.start.x, at.y - held.start.y);
        if (drag === null && distance < DRAG_START) return;
        if (drag === null) event.currentTarget.setPointerCapture(event.pointerId);
        setDrag(dragAt(held.id, at));
      },
      onPointerUp: (event: PointerEvent<HTMLDivElement>) => {
        const held = press.current;
        const landed =
          held && drag ? dragAt(held.id, { x: event.clientX, y: event.clientY }) : null;
        stop();
        if (landed) onDrop(landed.id, landed.slot);
      },
      onPointerCancel: stop,
    },
  };
}
