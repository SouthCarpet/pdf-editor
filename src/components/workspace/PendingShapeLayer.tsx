// Plan 177 A4 part S: the new highlights, notes, rectangles, ellipses, lines
// and ink strokes of one page, as the page shows them after a manual save.
//
// They are SVG under the Konva stage, not Konva shapes in it. A highlight
// colours the page as a marker does ("multiply"), and that works only on an
// element that lies directly on the page image, not inside a canvas of its own.
import { Check, ChevronUp, Key, MessageSquare, Text, X, type LucideIcon } from "lucide-react";
import { useId } from "react";
import type { PageViewport } from "pdfjs-dist";
import type { NoteIcon } from "@/bindings";
import type { ScreenRect } from "./detectedFieldGeometry";
import { shapePaint, type PendingShape } from "./pendingShapeGeometry";

const NOTE_ICONS: Record<NoteIcon, LucideIcon> = {
  comment: MessageSquare,
  check: Check,
  cross: X,
  key: Key,
  note: Text,
  insert: ChevronUp,
};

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
  const clipId = useId();
  const paint = shapePaint(shape, viewport);
  if (paint === null) return null;
  return (
    <g data-pending-shape={shape.type} clipPath={paint.clip && `url(#${clipId})`}>
      {paint.clip && (
        <clipPath id={clipId}>
          <rect {...paint.clip} />
        </clipPath>
      )}
      {paint.paths.map((path, index) => (
        <path
          key={index}
          d={path}
          fill={paint.fill ?? "none"}
          fillOpacity={paint.opacity}
          stroke={paint.stroke ?? "none"}
          strokeOpacity={paint.opacity}
          strokeWidth={paint.strokeWidth}
          strokeMiterlimit={10}
          style={paint.multiply ? { mixBlendMode: "multiply" } : undefined}
        />
      ))}
      {paint.note && <NoteGlyph {...paint.note} />}
    </g>
  );
}

function NoteGlyph({ icon, box }: { icon: NoteIcon; box: ScreenRect }) {
  const Icon = NOTE_ICONS[icon];
  const inset = box.width * 0.2;
  const size = box.width - 2 * inset;
  return (
    <Icon x={box.x + inset} y={box.y + inset} width={size} height={size} color="rgb(0, 0, 0)" />
  );
}
