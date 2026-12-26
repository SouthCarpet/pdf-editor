// Plan 177 A4 part S: the state of a drag of a new shape on the page.
//
// A drag shows as a preview and goes into the store once, at its end, so it is
// one step of Undo. A drag with no end (the page or the tool changes, the
// document closes) leaves the shape as it was.
import { useLayoutEffect, useRef, useState } from "react";
import type { PageViewport } from "pdfjs-dist";
import type { KonvaEventObject } from "konva/lib/Node";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import { shapesOnPage, type PendingShape, type ShapePlace } from "./pendingShapeGeometry";

/** A shape in the middle of a drag, at the place where the page shows it. */
interface Drag {
  clientId: string;
  place: ShapePlace;
}

export interface ShapeEditing {
  viewport: PageViewport;
  /** The shapes as the store has them. A drag starts from here. */
  stored: readonly PendingShape[];
  /** The shapes as the page shows them. */
  shown: readonly PendingShape[];
  selectedId: string | null;
  onSelect: (clientId: string) => void;
  onDrag: (drag: Drag | null) => void;
  onChange: (clientId: string, place: ShapePlace) => void;
}

export function useShapeEditing(
  annotations: readonly ClientAnnotation[],
  page: number,
  actions: Pick<ShapeEditing, "viewport" | "selectedId" | "onSelect" | "onChange">,
): ShapeEditing {
  const [drag, onDrag] = useState<Drag | null>(null);
  const stored = shapesOnPage(annotations, page);
  const shown = stored.map((shape) =>
    shape.__clientId === drag?.clientId ? ({ ...shape, ...drag.place } as PendingShape) : shape,
  );
  return { ...actions, stored, shown, onDrag };
}

/** The handlers of one node that the user drags. `placeAt` gives the shape for
 * the place of the node, or `null` when nothing changes. */
export function useShapeDrag(
  { onDrag, onChange }: ShapeEditing,
  clientId: string,
  placeAt: (x: number, y: number) => ShapePlace | null,
) {
  // Konva ends the drag of a node that goes away. That is no drop of the user.
  const isThere = useRef(false);
  useLayoutEffect(() => {
    isThere.current = true;
    return () => {
      isThere.current = false;
      onDrag(null);
    };
  }, [onDrag]);

  function placeOf(event: KonvaEventObject<DragEvent>): ShapePlace | null {
    return placeAt(event.target.x(), event.target.y());
  }
  return {
    onDragMove(event: KonvaEventObject<DragEvent>) {
      const place = placeOf(event);
      onDrag(place && { clientId, place });
    },
    onDragEnd(event: KonvaEventObject<DragEvent>) {
      if (!isThere.current) return;
      const place = placeOf(event);
      onDrag(null);
      if (place !== null) onChange(clientId, place);
    },
  };
}
