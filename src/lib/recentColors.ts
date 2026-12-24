// Per-tool recent-color memory. Persists the last 8 distinct colors a user
// picked, keyed by tool slug, in `localStorage`. Returns an array suitable
// for rendering as a row of small swatches above the color wheel.
const CAPACITY = 8;

/** The colours that fill the row before the user picked enough of them. */
const BASE_COLORS = ["#000000", "#ffffff", "#dc2626", "#2563eb", "#16a34a"];

function storageKey(toolKey: string): string {
  return `pdf-editor.recentColors.${toolKey}`;
}

export function getRecentColors(toolKey: string): string[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(storageKey(toolKey));
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(isColor).slice(0, CAPACITY);
  } catch {
    return [];
  }
}

function isColor(value: unknown): value is string {
  return typeof value === "string" && /^#([0-9a-f]{6}|[0-9a-f]{8})$/i.test(value);
}

/** The last colours of the tool, then the basic ones, each one once. */
export function quickColors(toolKey: string): string[] {
  const colors = [...getRecentColors(toolKey), ...BASE_COLORS].map((color) => color.toLowerCase());
  return [...new Set(colors)].slice(0, CAPACITY);
}

export function pushRecentColor(toolKey: string, color: string): void {
  if (typeof window === "undefined") return;
  if (!color || color === "transparent") return;
  try {
    const current = getRecentColors(toolKey);
    const next = [color, ...current.filter((c) => c.toLowerCase() !== color.toLowerCase())].slice(
      0,
      CAPACITY,
    );
    window.localStorage.setItem(storageKey(toolKey), JSON.stringify(next));
  } catch {
    // Storage may be unavailable (quota / privacy mode); fail silently.
  }
}
