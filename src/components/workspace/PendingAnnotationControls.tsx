// The bar of the selected text item on the page, whichever tool added the
// item (Forms or Annotations). Plain HTML over the page, because Konva has no
// real text input.
import { useEffect, useLayoutEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import type { TextStyle } from "@/bindings";
import { Button } from "@/components/ui/button";
import type { ScreenRect } from "./detectedFieldGeometry";
import { EDGE_GAP, placeStrip, type VisibleArea } from "./stripPlacement";
import { TextStyleControls } from "./TextStyleControls";

interface Props {
  /** The item, in pixels from the corner of the page. */
  screenRect: ScreenRect;
  text: string;
  style: TextStyle;
  onChangeText: (value: string) => void;
  onChangeStyle: (style: TextStyle) => void;
  onDelete: () => void;
  /** Closes the bar and keeps the item: the Confirm button, Enter in the text
   * field, and Escape while no list of the bar is open. */
  onConfirm: () => void;
}

/** The part of the page that the viewer shows, or `null` when the browser has
 * no layout. */
function visibleArea(strip: HTMLElement): VisibleArea | null {
  const viewer = strip.closest("main")?.getBoundingClientRect();
  const page = strip.parentElement?.getBoundingClientRect();
  if (!viewer || !page || viewer.width === 0) return null;
  return {
    left: viewer.left - page.left,
    top: viewer.top - page.top,
    right: viewer.right - page.left,
    bottom: viewer.bottom - page.top,
  };
}

/** Keeps the bar inside the viewer while the page scrolls, the window changes
 * its size or the bar gets another line. It writes the style itself: the
 * workspace puts the focus in the bar right after the first layout, and the
 * browser would scroll to a bar that is not in its place yet. */
function useStripPlace({ x, y, width, height }: ScreenRect) {
  const ref = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const strip = ref.current;
    if (strip === null) return;
    const viewer = strip.closest("main");
    const update = () => {
      const visible = visibleArea(strip);
      if (visible === null) return;
      strip.style.maxWidth = `${visible.right - visible.left - 2 * EDGE_GAP}px`;
      const size = { width: strip.offsetWidth, height: strip.offsetHeight };
      const place = placeStrip({ x, y, width, height }, size, visible);
      strip.style.left = `${place.left}px`;
      strip.style.top = `${place.top}px`;
    };
    update();
    const sizes = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(update);
    sizes?.observe(strip);
    if (viewer) sizes?.observe(viewer);
    viewer?.addEventListener("scroll", update);
    return () => {
      sizes?.disconnect();
      viewer?.removeEventListener("scroll", update);
    };
  }, [x, y, width, height]);

  return ref;
}

export function PendingAnnotationControls({
  screenRect,
  text,
  style,
  onChangeText,
  onChangeStyle,
  onDelete,
  onConfirm,
}: Props) {
  const { t } = useTranslation("workspace");
  const ref = useStripPlace(screenRect);

  // The focus can be in the bar or on the page. An open list, a dialog or a
  // field with a typed text takes its own Escape first and marks the event.
  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        onConfirm();
      }
    }
    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [onConfirm]);

  return (
    <div
      ref={ref}
      role="group"
      aria-label={t("pending_annotation.title")}
      className="absolute z-20 w-[44rem] space-y-2 rounded-[var(--radius-lg)] border border-[var(--color-border-strong)] bg-[var(--color-surface-raised)] p-2 text-xs"
      style={{ left: screenRect.x, top: screenRect.y + screenRect.height }}
    >
      <div className="flex gap-2">
        <label className="flex min-w-0 flex-1 items-center gap-2">
          <span className="text-[var(--color-text-muted)]">{t("pending_annotation.text_label")}</span>
          <input
            type="text"
            value={text}
            onChange={(event) => onChangeText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") onConfirm();
            }}
            className="k-input min-w-0 flex-1"
          />
        </label>
        <Button variant="outline" onClick={onDelete}>
          {t("pending_annotation.delete")}
        </Button>
        <Button onClick={onConfirm}>{t("pending_annotation.confirm")}</Button>
      </div>
      <TextStyleControls style={style} text={text} onChange={onChangeStyle} />
    </div>
  );
}
