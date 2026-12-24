// The colour wheel: the angle is the hue, the distance from the middle is the
// saturation. The arrow keys do the same as the pointer.
import { useRef, type KeyboardEvent, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { beginGesture } from "@/lib/gesture";
import type { Hsv } from "@/lib/color";
import { hsvToHex } from "@/lib/color";

const SIZE_PX = 144;
const KEY_STEP = 1;
const KEY_STEP_SHIFT = 10;

type HueAndSaturation = Pick<Hsv, "h" | "s">;

const HUES = "conic-gradient(red, yellow, lime, cyan, blue, magenta, red)";
const WHITE_MIDDLE = "radial-gradient(closest-side, white, transparent)";

function atPoint(event: PointerEvent<HTMLElement>): HueAndSaturation {
  const box = event.currentTarget.getBoundingClientRect();
  const right = event.clientX - (box.left + box.width / 2);
  const up = box.top + box.height / 2 - event.clientY;
  const degrees = (Math.atan2(right, up) * 180) / Math.PI;
  return {
    h: (degrees + 360) % 360,
    s: Math.min(1, Math.hypot(right, up) / (box.width / 2)),
  };
}

/** Left and right turn the hue, up and down change the saturation. */
function afterKey({ h, s }: HueAndSaturation, key: string, step: number): HueAndSaturation | null {
  const saturation = (percent: number) => Math.max(0, Math.min(1, Math.round(s * 100 + percent) / 100));
  switch (key) {
    case "ArrowRight":
      return { h: (Math.round(h) + step) % 360, s };
    case "ArrowLeft":
      return { h: (Math.round(h) - step + 360) % 360, s };
    case "ArrowUp":
      return { h, s: saturation(step) };
    case "ArrowDown":
      return { h, s: saturation(-step) };
    default:
      return null;
  }
}

interface ColorWheelProps {
  hsv: Hsv;
  onChange: (next: HueAndSaturation) => void;
}

export function ColorWheel({ hsv, onChange }: ColorWheelProps) {
  const { t } = useTranslation("common");
  const dragging = useRef(false);
  const angle = (hsv.h * Math.PI) / 180;

  function onKeyDown(event: KeyboardEvent) {
    const next = afterKey(hsv, event.key, event.shiftKey ? KEY_STEP_SHIFT : KEY_STEP);
    if (next === null) return;
    // The arrow keys also turn the pages.
    event.preventDefault();
    event.stopPropagation();
    onChange(next);
  }

  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label={t("color_picker.wheel")}
      aria-valuemin={0}
      aria-valuemax={360}
      aria-valuenow={Math.round(hsv.h)}
      aria-valuetext={t("color_picker.wheel_value", {
        hue: Math.round(hsv.h),
        saturation: Math.round(hsv.s * 100),
      })}
      className="relative mx-auto shrink-0 cursor-crosshair touch-none rounded-full border border-[var(--color-control)] outline-2 outline-offset-2 outline-transparent focus-visible:outline-[var(--color-focus)]"
      style={{ width: SIZE_PX, height: SIZE_PX, background: `${WHITE_MIDDLE}, ${HUES}` }}
      onKeyDown={onKeyDown}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        dragging.current = true;
        event.currentTarget.setPointerCapture?.(event.pointerId);
        beginGesture();
        onChange(atPoint(event));
      }}
      onPointerMove={(event) => {
        if (dragging.current) onChange(atPoint(event));
      }}
      onPointerUp={() => (dragging.current = false)}
      onPointerCancel={() => (dragging.current = false)}
    >
      <span
        aria-hidden="true"
        className="pointer-events-none absolute h-4 w-4 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white shadow-[0_0_0_1px_black]"
        style={{
          left: `${50 + 50 * hsv.s * Math.sin(angle)}%`,
          top: `${50 - 50 * hsv.s * Math.cos(angle)}%`,
          background: hsvToHex({ ...hsv, v: 1 }),
        }}
      />
    </div>
  );
}
