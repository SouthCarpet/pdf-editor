// Dates and numbers in the language and country of the UI language. A
// component that shows them also calls `useTranslation`, so it renders again
// when the language changes.
import i18n from "@/i18n";
import { formatLocale } from "@/lib/languages";

export function currentLocale(): string {
  return formatLocale(i18n.resolvedLanguage);
}

/** `value` with exactly `digits` decimals and no digit grouping. */
export function formatDecimal(value: number, digits: number): string {
  return new Intl.NumberFormat(currentLocale(), {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
    useGrouping: false,
  }).format(value);
}

/** A share from 0 to 1 as a whole percent, such as "42%". */
export function formatPercent(share: number): string {
  return new Intl.NumberFormat(currentLocale(), { style: "percent" }).format(share);
}
