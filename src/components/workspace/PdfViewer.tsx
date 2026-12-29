// Renders a single PDF.js page onto a canvas. The parent owns the
// active page index + zoom so the workspace can swap pages without
// remounting the canvas component.
import { useEffect, useRef } from "react";
import type * as pdfjs from "pdfjs-dist";
import { cn } from "@/lib/utils";
import { fitThumbnailSize } from "./thumbnailLayout";
import { PAGE_IMAGE_READY } from "./thumbnailCarry";

interface Props {
  pdf: pdfjs.PDFDocumentProxy;
  pageIndex: number;
  zoom: number;
  /** When set, the page is contain-fitted into this box (T1.5) instead of
   * using `zoom`. The canvas CSS size never exceeds the box. */
  fitBox?: { width: number; height: number };
  /** A turn on top of the one in the file, in degrees clockwise. */
  turn?: 0 | 90 | 180 | 270;
  className?: string;
  /** Plan 119 p1b: pdf.js ids (`"12R"`) of saved annotations not to draw,
   * because a pending edit replaces them. */
  hiddenAnnotationIds?: readonly string[];
}

// pdf.js `AnnotationMode.ENABLE_STORAGE`. A value import of pdfjs-dist here
// would load pdf.js in every test that mounts this component.
const ANNOTATION_MODE_ENABLE_STORAGE = 3;

export function PdfViewer({
  pdf,
  pageIndex,
  zoom,
  fitBox,
  turn = 0,
  className,
  hiddenAnnotationIds = NO_IDS,
}: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const drawnFrom = useRef<pdfjs.PDFDocumentProxy | null>(null);
  const fitWidth = fitBox?.width;
  const fitHeight = fitBox?.height;
  const hiddenKey = hiddenAnnotationIds.join(",");

  // pdf.js skips an annotation whose storage entry says `noView` when the
  // page renders with ENABLE_STORAGE. The ids are cleared again on change.
  useEffect(() => {
    const ids = hiddenKey === "" ? [] : hiddenKey.split(",");
    for (const id of ids) holdHidden(pdf, id);
    return () => {
      for (const id of ids) releaseHidden(pdf, id);
    };
  }, [pdf, hiddenKey]);

  useEffect(() => {
    let cancelled = false;
    let renderTask: ReturnType<pdfjs.PDFPageProxy["render"]> | null = null;
    const box = fitWidth !== undefined && fitHeight !== undefined ? { width: fitWidth, height: fitHeight } : null;
    const draw = async () => {
      const page = await pdf.getPage(pageIndex + 1);
      if (box) await bigPagesDrawn(pdf);
      if (cancelled) return;
      const viewport = viewportOf(page, turn, box, zoom);
      const canvas = canvasRef.current;
      if (!canvas) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      const width = Math.ceil(viewport.width);
      const height = Math.ceil(viewport.height);
      const fromOtherFile = drawnFrom.current !== null && drawnFrom.current !== pdf;
      const keep = !box && fromOtherFile && showsPage(canvas, pageIndex, width, height);
      const target = keep ? document.createElement("canvas") : canvas;
      if (!keep) drawnFrom.current = null;
      target.width = width;
      target.height = height;
      fitCanvas(canvas, box);
      renderTask = page.render({
        canvas: target,
        canvasContext: keep ? target.getContext("2d")! : ctx,
        viewport,
        annotationMode: ANNOTATION_MODE_ENABLE_STORAGE,
      });
      await renderTask.promise;
      if (!cancelled) {
        if (keep) replacePicture(canvas, ctx, target);
        drawnFrom.current = pdf;
        canvas.dataset.renderedPage = String(pageIndex);
        canvas.dispatchEvent(new Event(PAGE_IMAGE_READY, { bubbles: true }));
      }
    };
    const drawing = draw();
    if (!box) announceBigPage(pdf, drawing);
    drawing.catch((err) => {
      // RenderingCancelledException is fine; the next effect already kicked
      // off a fresh render. Anything else is worth logging.
      if (err?.name !== "RenderingCancelledException") {
        console.error("PdfViewer render failed:", err);
      }
    });
    return () => {
      cancelled = true;
      renderTask?.cancel();
    };
  }, [pdf, pageIndex, zoom, fitWidth, fitHeight, turn, hiddenKey]);

  return (
    <canvas
      ref={canvasRef}
      data-page-image={pageIndex}
      className={cn(fitBox && "max-h-full max-w-full object-contain", className)}
    />
  );
}

const NO_IDS: readonly string[] = [];

type Box = { width: number; height: number } | null;

function viewportOf(page: pdfjs.PDFPageProxy, turn: number, box: Box, zoom: number): pdfjs.PageViewport {
  const turned = turn === 0 ? {} : { rotation: (page.rotate + turn) % 360 };
  const base = page.getViewport({ scale: 1, ...turned });
  const scale = box ? fitThumbnailSize(base.width, base.height, box.width, box.height).scale : zoom;
  return page.getViewport({ scale, ...turned });
}

function fitCanvas(canvas: HTMLCanvasElement, box: Box): void {
  canvas.style.width = box ? "auto" : "";
  canvas.style.height = box ? "auto" : "";
  canvas.style.maxWidth = box ? `${box.width}px` : "";
  canvas.style.maxHeight = box ? `${box.height}px` : "";
}

/** A save loads the file again. The picture of the page before the save stays
 * until the new one is drawn, when it is the same page with the same size. */
function showsPage(canvas: HTMLCanvasElement, pageIndex: number, width: number, height: number): boolean {
  return canvas.dataset.renderedPage === String(pageIndex) && canvas.width === width && canvas.height === height;
}

function replacePicture(canvas: HTMLCanvasElement, ctx: CanvasRenderingContext2D, from: HTMLCanvasElement): void {
  canvas.width = from.width;
  ctx.drawImage(from, 0, 0);
  // Frees the memory of the second picture now, not at the next collection.
  from.width = 0;
}

// The worker of pdf.js reads one scan after another, and the strip asks first.
// The small pictures of a file wait until its big pages are drawn or gone.
const bigPages = new WeakMap<pdfjs.PDFDocumentProxy, Set<Promise<void>>>();

function announceBigPage(pdf: pdfjs.PDFDocumentProxy, drawing: Promise<void>): void {
  const drawings = bigPages.get(pdf) ?? new Set();
  bigPages.set(pdf, drawings);
  drawings.add(drawing);
  const done = () => drawings.delete(drawing);
  drawing.then(done, done);
}

async function bigPagesDrawn(pdf: pdfjs.PDFDocumentProxy): Promise<void> {
  await Promise.allSettled(bigPages.get(pdf) ?? []);
}

// Plan 119 p1c: book mode mounts two viewers on one document, and both hide
// the value being edited. The storage entry is per document, so it is held
// once per viewer and removed when the last viewer lets go.
const hiddenHolds = new WeakMap<pdfjs.PDFDocumentProxy, Map<string, number>>();

function holdHidden(pdf: pdfjs.PDFDocumentProxy, id: string): void {
  const holds = hiddenHolds.get(pdf) ?? new Map<string, number>();
  hiddenHolds.set(pdf, holds);
  holds.set(id, (holds.get(id) ?? 0) + 1);
  pdf.annotationStorage.setValue(id, { noView: true });
}

function releaseHidden(pdf: pdfjs.PDFDocumentProxy, id: string): void {
  const holds = hiddenHolds.get(pdf);
  const remaining = (holds?.get(id) ?? 1) - 1;
  if (remaining > 0) {
    holds?.set(id, remaining);
    return;
  }
  holds?.delete(id);
  pdf.annotationStorage.remove(id);
}
