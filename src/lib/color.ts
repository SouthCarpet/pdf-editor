// Colours of the colour picker: the texts that a person types, and the hue,
// saturation and value of the wheel. A colour is `#rrggbb` in small letters.

/** The checks that show through where a picture or a fill has no colour. */
export const NO_FILL_PATTERN = "repeating-conic-gradient(#ccc 0 25%, #fff 0 50%) 0/8px 8px";

/** `h` in degrees, `s` and `v` from 0 to 1. */
export interface Hsv {
  h: number;
  s: number;
  v: number;
}

/** The colour of a typed text, `#rgb` or `#rrggbb`, with or without `#`;
 * `null` for a text that is no colour. */
export function parseHex(text: string): string | null {
  const digits = text.replace(/\s/g, "").replace(/^#/, "").toLowerCase();
  if (/^[0-9a-f]{6}$/.test(digits)) return `#${digits}`;
  if (/^[0-9a-f]{3}$/.test(digits)) return `#${digits.replace(/./g, "$&$&")}`;
  return null;
}

export function hexToHsv(hex: string): Hsv {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
  const v = Math.max(r, g, b);
  const range = v - Math.min(r, g, b);
  if (range === 0) return { h: 0, s: 0, v };
  let sixth = (r - g) / range + 4;
  if (v === r) sixth = (g - b) / range;
  else if (v === g) sixth = (b - r) / range + 2;
  return { h: (sixth * 60 + 360) % 360, s: range / v, v };
}

export function hsvToHex({ h, s, v }: Hsv): string {
  const channel = (offset: number) => {
    const k = (offset + h / 60) % 6;
    const value = v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
    return Math.round(value * 255).toString(16).padStart(2, "0");
  };
  return `#${channel(5)}${channel(3)}${channel(1)}`;
}
