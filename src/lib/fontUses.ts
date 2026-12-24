// How often the user chose each font family. The font list shows the five
// most used families at the top. The counts stay on this PC, in localStorage.

const STORAGE_KEY = "pdf-editor.fontUses";
/** Version 1.1 kept the last five fonts here. */
const OLD_KEY = "pdf-editor.recentFonts";
const TOP_COUNT = 5;

/** The families that fill the top group before the user chose five fonts. */
export const BASIC_FONTS = ["Arial", "Times New Roman", "Calibri", "Segoe UI", "Courier New"] as const;

export type FontUses = Readonly<Record<string, number>>;

export function readFontUses(): FontUses {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    if (typeof stored !== "object" || stored === null) return {};
    return Object.fromEntries(
      Object.entries(stored).filter(([, count]) => typeof count === "number" && count > 0),
    );
  } catch {
    return {};
  }
}

/** Call once for each choice of the user, not for each draw of the list. */
export function countFontUse(family: string): void {
  const uses = readFontUses();
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ ...uses, [family]: (uses[family] ?? 0) + 1 }));
    localStorage.removeItem(OLD_KEY);
  } catch {
    // The storage is full or blocked: the group keeps its last order.
  }
}

/** Up to five of the installed families: the most used, then basic ones. */
export function topFonts(installed: readonly string[], uses: FontUses): string[] {
  const used = Object.keys(uses).sort((a, b) => uses[b] - uses[a] || a.localeCompare(b));
  return [...new Set([...used, ...BASIC_FONTS])]
    .filter((family) => installed.includes(family))
    .slice(0, TOP_COUNT);
}
