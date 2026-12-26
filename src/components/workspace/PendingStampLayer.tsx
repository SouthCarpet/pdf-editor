import { withAlpha } from "@/lib/tokens";
import { useCanvasColors, canvasOutline } from "./useCanvasColors";
import { useEffect, useState } from "react";
import type { PageViewport } from "pdfjs-dist";
import type { KonvaEventObject } from "konva/lib/Node";
import type { Vector2d } from "konva/lib/types";
import { Group, Image as KonvaImage, Rect } from "react-konva";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import { toScreenRect, type ScreenRect } from "./detectedFieldGeometry";
import { toPdfRect } from "./pendingAnnotationGeometry";
import {
  defaultStampRect,
  resizeStampRect,
  type StampAnnotation,
  type StampCorner,
} from "./signaturePlacement";
import { useLocalPngUrl } from "./useLocalPngUrl";

type PendingStamp = ClientAnnotation & StampAnnotation;

interface PlacementAsset {
  imagePath: string;
  aspectRatio: number;
}

interface Props {
  page: number;
  pageWidth: number;
  pageHeight: number;
  viewport: PageViewport;
  annotations: ClientAnnotation[];
  selectedId: string | null;
  placement: PlacementAsset | null;
  onSelect: (clientId: string) => void;
  onRectChange: (clientId: string, rect: [number, number, number, number]) => void;
  onPlace: (rect: [number, number, number, number]) => void;
}

const HANDLE_SIZE = 9;

function useHtmlImage(url: string | null): HTMLImageElement | null {
  const [loaded, setLoaded] = useState<{ url: string; image: HTMLImageElement } | null>(null);
  useEffect(() => {
    if (url === null) return;
    const next = new Image();
    next.onload = () => setLoaded({ url, image: next });
    next.src = url;
    return () => {
      next.onload = null;
    };
  }, [url]);
  return loaded?.url === url ? loaded.image : null;
}

function pointerScreen(event: KonvaEventObject<MouseEvent | TouchEvent>): [number, number] | null {
  const point = event.target.getStage()?.getPointerPosition();
  return point === null || point === undefined ? null : [point.x, point.y];
}

export function PendingStampLayer({
  page,
  pageWidth,
  pageHeight,
  viewport,
  annotations,
  selectedId,
  placement,
  onSelect,
  onRectChange,
  onPlace,
}: Props) {
  const colors = useCanvasColors();
  // The picture under the pointer. A preview of another picture has the wrong
  // size, so it waits for the next move of the pointer.
  const [preview, setPreview] = useState<{ imagePath: string; rect: ScreenRect | null } | null>(null);
  const previewRect = preview?.imagePath === placement?.imagePath ? (preview?.rect ?? null) : null;
  const placementUrl = useLocalPngUrl(placement?.imagePath ?? null);
  const placementImage = useHtmlImage(placement === null ? null : placementUrl);
  const items = annotations.filter(
    (annotation): annotation is PendingStamp => annotation.type === "stamp" && annotation.page === page,
  );

  function updatePreview(event: KonvaEventObject<MouseEvent | TouchEvent>) {
    if (placement === null) return;
    const screenPoint = pointerScreen(event);
    if (screenPoint === null) return;
    const pdfPoint = viewport.convertToPdfPoint(screenPoint[0], screenPoint[1]);
    const rect = defaultStampRect(pageWidth, pageHeight, placement.aspectRatio, [
      pdfPoint[0],
      pdfPoint[1],
    ]);
    setPreview({ imagePath: placement.imagePath, rect: toScreenRect(rect, viewport) });
  }

  function place(event: KonvaEventObject<MouseEvent | TouchEvent>) {
    if (placement === null) return;
    const screenPoint = pointerScreen(event);
    if (screenPoint === null) return;
    const pdfPoint = viewport.convertToPdfPoint(screenPoint[0], screenPoint[1]);
    setPreview(null);
    onPlace(
      defaultStampRect(pageWidth, pageHeight, placement.aspectRatio, [pdfPoint[0], pdfPoint[1]]),
    );
  }

  return (
    <Group>
      {placement !== null && (
        <Rect
          width={viewport.width}
          height={viewport.height}
          fill={withAlpha(colors.accent, 0.001)}
          onMouseMove={updatePreview}
          onTouchMove={updatePreview}
          onClick={place}
          onTap={place}
        />
      )}
      {items.map((item) => (
        <PendingStampItem
          key={item.__clientId}
          item={item}
          viewport={viewport}
          selected={item.__clientId === selectedId}
          onSelect={() => onSelect(item.__clientId)}
          onRectChange={(rect) => onRectChange(item.__clientId, rect)}
        />
      ))}
      {placement !== null && placementImage !== null && previewRect !== null && (
        <KonvaImage
          image={placementImage}
          x={previewRect.x}
          y={previewRect.y}
          width={previewRect.width}
          height={previewRect.height}
          opacity={0.72}
          listening={false}
        />
      )}
    </Group>
  );
}

function PendingStampItem({
  item,
  viewport,
  selected,
  onSelect,
  onRectChange,
}: {
  item: PendingStamp;
  viewport: PageViewport;
  selected: boolean;
  onSelect: () => void;
  onRectChange: (rect: [number, number, number, number]) => void;
}) {
  const colors = useCanvasColors();
  const url = useLocalPngUrl(item.image_path);
  const image = useHtmlImage(url);
  // Corner handles preview locally while dragging and commit once on
  // release (plan 062 final fix wave F6), the same fix as the crop
  // overlay: `onRectChange` pushes one undo entry per call, so a
  // per-move commit burned one history entry per pixel of drag. Declared
  // before the early return below so hook order stays stable.
  const [previewScreen, setPreviewScreen] = useState<ScreenRect | null>(null);
  const baseScreen = toScreenRect(item.rect, viewport);
  if (baseScreen === null) return null;
  const visible = previewScreen ?? baseScreen;
  const currentRect = toPdfRect(visible, viewport);
  const widthPt = Math.abs(currentRect[2] - currentRect[0]);
  const heightPt = Math.abs(currentRect[3] - currentRect[1]);
  const aspectRatio = heightPt > 0 ? widthPt / heightPt : 1;
  const scale = item.scale ?? 1;
  const corners: { corner: StampCorner; x: number; y: number }[] = [
    { corner: "top-left", x: visible.x, y: visible.y },
    { corner: "top-right", x: visible.x + visible.width, y: visible.y },
    { corner: "bottom-left", x: visible.x, y: visible.y + visible.height },
    { corner: "bottom-right", x: visible.x + visible.width, y: visible.y + visible.height },
  ];

  function onDragEnd(event: KonvaEventObject<DragEvent>) {
    onRectChange(
      toPdfRect(
        {
          x: event.target.x(),
          y: event.target.y(),
          width: visible.width,
          height: visible.height,
        },
        viewport,
      ),
    );
  }

  function cornerResizeRect(
    corner: StampCorner,
    event: KonvaEventObject<DragEvent>,
  ): [number, number, number, number] {
    const screenPoint: [number, number] = [
      event.target.x() + HANDLE_SIZE / 2,
      event.target.y() + HANDLE_SIZE / 2,
    ];
    const pdfPoint = viewport.convertToPdfPoint(screenPoint[0], screenPoint[1]);
    return resizeStampRect(currentRect, corner, [pdfPoint[0], pdfPoint[1]], aspectRatio);
  }

  function onCornerDragMove(corner: StampCorner) {
    return (event: KonvaEventObject<DragEvent>) => {
      const next = toScreenRect(cornerResizeRect(corner, event), viewport);
      if (next !== null) setPreviewScreen(next);
    };
  }

  function onCornerDragEnd(corner: StampCorner) {
    return (event: KonvaEventObject<DragEvent>) => {
      const next = cornerResizeRect(corner, event);
      setPreviewScreen(null);
      onRectChange(next);
    };
  }

  return (
    <Group>
      <Group
        x={visible.x}
        y={visible.y}
        draggable={selected}
        onClick={onSelect}
        onTap={onSelect}
        onDragEnd={onDragEnd}
      >
        {image !== null && (
          <KonvaImage
            image={image}
            x={visible.width / 2}
            y={visible.height / 2}
            width={visible.width * scale}
            height={visible.height * scale}
            offsetX={(visible.width * scale) / 2}
            offsetY={(visible.height * scale) / 2}
            opacity={item.opacity ?? 1}
            rotation={-(item.rotation ?? 0)}
          />
        )}
        <Rect
          width={visible.width}
          height={visible.height}
          {...canvasOutline(selected, colors.accent)}
        />
      </Group>
      {selected &&
        corners.map(({ corner, x, y }) => (
          <Rect
            key={corner}
            name={`resize-${corner}`}
            x={x - HANDLE_SIZE / 2}
            y={y - HANDLE_SIZE / 2}
            width={HANDLE_SIZE}
            height={HANDLE_SIZE}
            fill={colors.accent}
            draggable
            dragBoundFunc={(position: Vector2d) => position}
            onDragMove={onCornerDragMove(corner)}
            onDragEnd={onCornerDragEnd(corner)}
          />
        ))}
    </Group>
  );
}
