// Plan 177 A4 part S: the new highlights, notes, rectangles, ellipses, lines
// and ink strokes of one page, as the page shows them after a manual save.
//
// They are SVG under the Konva stage, not Konva shapes in it. A highlight
// colours the page as a marker does ("multiply"), and that works only on an
// element that lies directly on the page image, not inside a canvas of its own.
import type { PageViewport } from "pdfjs-dist";
import type { PendingShape } from "./pendingShapeGeometry";
import { shapePaint } from "./pendingShapePaint";

interface Props {
  width: number;
  height: number;
  viewport: PageViewport;
  shapes: readonly PendingShape[];
}

/** Takes no pointer events: the stage above it has the targets. */
export function PendingShapeLayer({ width, height, viewport, shapes }: Props) {
  return (
    <svg
      aria-hidden="true"
      width={width}
      height={height}
      className="pointer-events-none absolute inset-0"
    >
      {shapes.map((shape) => (
        <ShapePicture key={shape.__clientId} shape={shape} viewport={viewport} />
      ))}
    </svg>
  );
}

function ShapePicture({ shape, viewport }: { shape: PendingShape; viewport: PageViewport }) {
  const parts = shapePaint(shape, viewport);
  if (parts === null) return null;
  return (
    <g data-pending-shape={shape.type}>
      {parts.map(({ path, fill, stroke, strokeWidth, dash, round, opacity, multiply }, index) => (
        <path
          key={index}
          d={path}
          fill={fill ?? "none"}
          stroke={stroke ?? "none"}
          strokeWidth={strokeWidth}
          strokeDasharray={dash?.join(" ")}
          strokeLinecap={round ? "round" : "butt"}
          strokeLinejoin={round ? "round" : "miter"}
          strokeMiterlimit={10}
          opacity={opacity}
          style={multiply ? { mixBlendMode: "multiply" } : undefined}
        />
      ))}
    </g>
  );
}
