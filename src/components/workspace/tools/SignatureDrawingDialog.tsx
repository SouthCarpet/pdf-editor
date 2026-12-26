import { useCallback, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { useTranslation } from "react-i18next";
import type { SignatureRecord } from "@/bindings";
import { Button } from "@/components/ui/button";
import { ColorPicker } from "@/components/ui/color-picker";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { pngBytes } from "@/lib/pngBytes";
import { commandErrorText } from "@/lib/saveError";
import { cn } from "@/lib/utils";
import { useSignatureStore } from "@/stores/signatureStore";

const DRAWING_WIDTH = 480;
const DRAWING_HEIGHT = 180;
const RASTER_SCALE = 2;
/** The area is white paper in each theme, so the pen does not follow the
 * theme: the user sees what the page will show. */
const FIRST_PEN_COLOR = "#111827";

interface Props {
  open: boolean;
  onClose: () => void;
  onSaved: (signature: SignatureRecord) => void;
}

export function SignatureDrawingDialog({ open, onClose, onSaved }: Props) {
  const { t } = useTranslation("workspace");
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const drawingRef = useRef(false);
  const [penWidth, setPenWidth] = useState(3);
  const [color, setColor] = useState(FIRST_PEN_COLOR);
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const createFromPngBytes = useSignatureStore((state) => state.createFromPngBytes);

  const initializeCanvas = useCallback((canvas: HTMLCanvasElement | null) => {
    canvasRef.current = canvas;
    if (canvas === null) return;
    canvas.width = DRAWING_WIDTH * RASTER_SCALE;
    canvas.height = DRAWING_HEIGHT * RASTER_SCALE;
    canvas.getContext("2d")?.setTransform(RASTER_SCALE, 0, 0, RASTER_SCALE, 0, 0);
  }, []);

  if (!open) return null;

  function point(event: ReactPointerEvent<HTMLCanvasElement>): [number, number] {
    const rect = event.currentTarget.getBoundingClientRect();
    return [
      ((event.clientX - rect.left) * DRAWING_WIDTH) / rect.width,
      ((event.clientY - rect.top) * DRAWING_HEIGHT) / rect.height,
    ];
  }

  function startDrawing(event: ReactPointerEvent<HTMLCanvasElement>) {
    const context = event.currentTarget.getContext("2d");
    if (context === null) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const [x, y] = point(event);
    context.beginPath();
    context.moveTo(x, y);
    context.strokeStyle = color;
    context.lineWidth = penWidth;
    context.lineCap = "round";
    context.lineJoin = "round";
    drawingRef.current = true;
  }

  function continueDrawing(event: ReactPointerEvent<HTMLCanvasElement>) {
    if (!drawingRef.current) return;
    const context = event.currentTarget.getContext("2d");
    if (context === null) return;
    const [x, y] = point(event);
    context.lineTo(x, y);
    context.stroke();
  }

  function stopDrawing() {
    drawingRef.current = false;
  }

  function clearDrawing() {
    const canvas = canvasRef.current;
    const context = canvas?.getContext("2d");
    if (canvas === null || context === null || context === undefined) return;
    context.save();
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.clearRect(0, 0, canvas.width, canvas.height);
    context.restore();
  }

  async function saveDrawing() {
    const canvas = canvasRef.current;
    if (canvas === null || name.trim() === "") return;
    setSaving(true);
    setError(null);
    try {
      const stored = await createFromPngBytes(await pngBytes(canvas), name.trim(), "signature");
      if (stored.ok) onSaved(stored.picture);
      else setError(stored.error);
    } catch (cause) {
      setError(commandErrorText(cause));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent
        closeLabel={t("signature.drawing.cancel")}
        className="w-[min(560px,calc(100vw-2rem))] space-y-4"
      >
        <DialogHeader>
          <DialogTitle>{t("signature.drawing.title")}</DialogTitle>
          <DialogDescription>{t("signature.drawing.description")}</DialogDescription>
        </DialogHeader>

        <canvas
          ref={initializeCanvas}
          aria-label={t("signature.drawing.canvas")}
          className="h-[180px] w-full touch-none border border-[var(--color-border)] page-white"
          onPointerDown={startDrawing}
          onPointerMove={continueDrawing}
          onPointerUp={stopDrawing}
          onPointerCancel={stopDrawing}
        />

        <div className="flex flex-wrap items-center gap-3">
          <fieldset className="flex items-center gap-1">
            <legend className="sr-only">{t("signature.drawing.pen_width")}</legend>
            {[2, 3, 5].map((width) => (
              <button
                key={width}
                type="button"
                aria-pressed={penWidth === width}
                onClick={() => setPenWidth(width)}
                className={cn(
                  "min-h-[var(--control-h)] min-w-[var(--control-h)] rounded-md px-2 text-xs tabular-nums transition-colors focus-visible:ring-2 focus-visible:ring-[var(--color-focus)] focus-visible:ring-offset-2 focus-visible:outline-none",
                  penWidth === width
                    ? "bg-[var(--color-accent)] text-[var(--color-on-accent)]"
                    : "bg-[var(--color-surface-raised)] hover:bg-[var(--color-surface-hover)]"
                )}
              >
                {width}
              </button>
            ))}
          </fieldset>
          <ColorPicker
            value={color}
            onChange={setColor}
            label={t("signature.drawing.color")}
            toolKey="signature"
          />
          <Button type="button" variant="ghost" onClick={clearDrawing}>
            {t("signature.drawing.clear")}
          </Button>
        </div>

        <label className="block text-xs font-medium">
          {t("signature.drawing.name")}
          <input
            value={name}
            onChange={(event) => setName(event.target.value)}
            className="k-input w-full min-w-0"
          />
        </label>

        {error !== null && (
          <p role="alert" className="text-xs text-pretty text-[var(--color-danger)]">
            {error}
          </p>
        )}

        <div className="flex justify-end gap-2">
          <Button type="button" variant="ghost" onClick={onClose} disabled={saving}>
            {t("signature.drawing.cancel")}
          </Button>
          <Button
            type="button"
            onClick={() => void saveDrawing()}
            disabled={saving || name.trim() === ""}
          >
            {saving ? t("signature.drawing.saving") : t("signature.drawing.save")}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
