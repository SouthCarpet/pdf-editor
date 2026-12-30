// Phase 14 Task 75 - Delta Y warning edge, Kaliber r4 (plan 119 K3b).
//
// Custom xyflow edge component. Draws the default bezier line, then
// overlays a small caution badge in the middle when the edge has a warning.
// The badge is a button: its name is the sentence of the warning, and a click
// selects the connection, so the panel on the right shows the sentence.
// The line and badge use the warning token; the badge has no shadow.
import {
  BaseEdge,
  EdgeLabelRenderer,
  getBezierPath,
  type EdgeProps,
} from "@xyflow/react";
import { TriangleAlert } from "lucide-react";
import { usePipelineStore } from "@/stores/pipelineStore";

interface WarningEdgeData {
  warning?: string | null;
  [key: string]: unknown;
}

function lineColour(selected?: boolean, warning?: string | null) {
  if (selected) return "var(--color-accent)";
  return warning ? "var(--color-warning)" : undefined;
}

export function WarningEdge(props: EdgeProps) {
  const selectEdge = usePipelineStore((s) => s.selectEdge);
  const {
    id,
    sourceX,
    sourceY,
    targetX,
    targetY,
    sourcePosition,
    targetPosition,
    style,
    markerEnd,
    data,
    selected,
  } = props;
  const [edgePath, labelX, labelY] = getBezierPath({
    sourceX,
    sourceY,
    targetX,
    targetY,
    sourcePosition,
    targetPosition,
  });
  const warning = (data as WarningEdgeData | undefined)?.warning;
  return (
    <>
      <BaseEdge
        id={id}
        path={edgePath}
        markerEnd={markerEnd}
        style={{
          ...style,
          stroke: lineColour(selected, warning) ?? style?.stroke,
          strokeWidth: selected ? 4 : warning ? 2 : style?.strokeWidth,
        }}
      />
      {warning && (
        <EdgeLabelRenderer>
          <button
            type="button"
            style={{
              position: "absolute",
              transform: `translate(-50%, -50%) translate(${labelX}px, ${labelY}px)`,
              pointerEvents: "all",
            }}
            className="nodrag nopan rounded-full bg-[var(--color-warning-soft)] p-1 text-[var(--color-text)] ring-1 ring-[var(--color-warning)]"
            aria-label={warning}
            title={warning}
            onClick={() => selectEdge(id)}
          >
            <TriangleAlert size={14} aria-hidden="true" />
          </button>
        </EdgeLabelRenderer>
      )}
    </>
  );
}
