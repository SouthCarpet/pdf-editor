// Plan 177 A4 part S: what the pointer meets of the new shapes on the page.
// The shapes themselves are SVG under the Konva stage (`PendingShapeLayer`),
// so a target is a clear path on the stage. `ShapeTargets` lies under the
// texts, the stamps and the fields, and none of them loses a click.
import type { ReactNode } from "react";
import type { Vector2d } from "konva/lib/types";
import { Group, Path, Rect } from "react-konva";
import { canvasOutline, useCanvasColors } from "./useCanvasColors";
import {
  dragHandle,
  moveShape,
  selectionBox,
  shapeHandles,
  shapeTarget,
  type HandleName,
} from "./pendingShapeEdit";
import type { PendingShape } from "./pendingShapeGeometry";
import { useShapeDrag, type ShapeEditing } from "./useShapeEditing";

const HANDLE_SIZE = 9;

/** Moves the shape when the user drags `children`. */
function MoveTarget({
  name,
  editing,
  shape,
  children,
}: {
  name: string;
  editing: ShapeEditing;
  shape: PendingShape;
  children: ReactNode;
}) {
  const clientId = shape.__clientId;
  const drag = useShapeDrag(editing, clientId, (dx, dy) => moveShape(shape, editing.viewport, dx, dy));
  return (
    <Group
      name={name}
      draggable={clientId === editing.selectedId}
      onClick={() => editing.onSelect(clientId)}
      onTap={() => editing.onSelect(clientId)}
      onDragMove={drag.onDragMove}
      onDragEnd={(event) => {
        drag.onDragEnd(event);
        // The new place is in the shape now, not in the node.
        event.target.position({ x: 0, y: 0 });
      }}
    >
      {children}
    </Group>
  );
}

const selectedOf = (shapes: readonly PendingShape[], id: string | null) =>
  shapes.find((shape) => shape.__clientId === id);

/** The later shape is on top. The box of the selected one is under them all,
 * so each shape inside it can still be selected. */
export function ShapeTargets(editing: ShapeEditing) {
  const { viewport, stored, selectedId } = editing;
  const selected = selectedOf(stored, selectedId);
  const box = selected && selectionBox(selected, viewport);
  return (
    <Group>
      {selected && box && (
        <MoveTarget key={selected.__clientId} name="shape-box" editing={editing} shape={selected}>
          <Rect {...box} fill="transparent" />
        </MoveTarget>
      )}
      {stored.map((shape) => (
        <PaintTarget key={shape.__clientId} editing={editing} shape={shape} />
      ))}
    </Group>
  );
}

function PaintTarget({ editing, shape }: { editing: ShapeEditing; shape: PendingShape }) {
  const parts = shapeTarget(shape, editing.viewport);
  if (parts.length === 0) return null;
  return (
    <MoveTarget name={`shape-${shape.__clientId}`} editing={editing} shape={shape}>
      {parts.map(({ path, filled, penPx }, index) => (
        <Path
          key={index}
          data={path}
          name={`paint-${shape.__clientId}-${index}`}
          fill="transparent"
          // Without this, Konva takes a click anywhere inside a closed path.
          fillEnabled={filled}
          stroke={penPx > 0 ? "transparent" : undefined}
          hitStrokeWidth={penPx}
        />
      ))}
    </MoveTarget>
  );
}

/** The outline and the handles of the selected shape. */
export function ShapeSelection(editing: ShapeEditing) {
  const { viewport, stored, shown, selectedId } = editing;
  const colors = useCanvasColors();
  const shape = selectedOf(stored, selectedId);
  const picture = selectedOf(shown, selectedId);
  const box = picture && selectionBox(picture, viewport);
  if (!shape || !picture || !box) return null;
  return (
    <Group>
      <Rect name="shape-outline" {...box} {...canvasOutline(true, colors.accent)} listening={false} />
      {shapeHandles(picture, viewport).map(({ id, x, y }) => (
        <Handle key={`${shape.__clientId}-${id}`} editing={editing} shape={shape} id={id} x={x} y={y} color={colors.accent} />
      ))}
    </Group>
  );
}

function Handle({
  editing,
  shape,
  id,
  x,
  y,
  color,
}: {
  editing: ShapeEditing;
  shape: PendingShape;
  id: HandleName;
  x: number;
  y: number;
  color: string;
}) {
  const { viewport } = editing;
  const corner = (item: PendingShape): Vector2d => {
    const handle = shapeHandles(item, viewport).find((one) => one.id === id) ?? { x, y };
    return { x: handle.x - HANDLE_SIZE / 2, y: handle.y - HANDLE_SIZE / 2 };
  };
  const start = corner(shape);
  const placeAt = (left: number, top: number) =>
    dragHandle(shape, viewport, id, left - start.x, top - start.y);
  const drag = useShapeDrag(editing, shape.__clientId, placeAt);
  return (
    <Rect
      name={`resize-${id}`}
      x={x - HANDLE_SIZE / 2}
      y={y - HANDLE_SIZE / 2}
      width={HANDLE_SIZE}
      height={HANDLE_SIZE}
      fill={color}
      draggable
      // The handle stays on the shape, also when the pointer goes on.
      dragBoundFunc={(position: Vector2d) =>
        corner({ ...shape, ...placeAt(position.x, position.y) } as PendingShape)
      }
      {...drag}
    />
  );
}
