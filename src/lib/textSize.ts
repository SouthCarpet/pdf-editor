// Text sizes in points: the range that a save writes (`TextStyle.size_pt`)
// and the texts of the size field.
import { formatLocale } from "@/lib/languages";

export const MIN_SIZE_PT = 4;
export const MAX_SIZE_PT = 400;

/** The sizes of the list beside the field. */
export const SIZE_CHOICES = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72] as const;

export function clampSize(size: number): number {
  return Math.min(MAX_SIZE_PT, Math.max(MIN_SIZE_PT, size));
}

/** The size that a typed text means, inside the range; `null` for a text
 * that is no size. A comma and a point both separate the decimals. */
export function parseSize(text: string): number | null {
  const typed = text.trim().replace(",", ".");
  return /^\d+(\.\d+)?$/.test(typed) ? clampSize(Number(typed)) : null;
}

export function formatSize(size: number, language: string): string {
  return new Intl.NumberFormat(formatLocale(language), { maximumFractionDigits: 2, useGrouping: false }).format(size);
}
