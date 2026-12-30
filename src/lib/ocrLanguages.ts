// The OCR languages of an engine. Rust gives the installed ones
// (`listOcrBackends`); no screen has its own list (plan 177 A3).
import type { AppLanguage } from "@/lib/languages";

/** The Tesseract code of each interface language. */
const CODE_OF: Record<AppLanguage, string> = {
  "en-GB": "eng",
  "en-US": "eng",
  sk: "slk",
  cs: "ces",
  fr: "fra",
  de: "deu",
  it: "ita",
  pl: "pol",
  es: "spa",
  pt: "por",
};

/** English when it is installed, else the first installed language, else null. */
export function defaultOcrLanguage(installed: readonly string[]): string | null {
  return installed.find((code) => code.toLowerCase() === "eng") ?? installed[0] ?? null;
}

/** The languages that OCR of an open document starts with (plan 177 A4,
 * controller call 14): the last used ones (`slk` or `slk+eng`), then the
 * language of the interface, then `defaultOcrLanguage`. A choice counts only
 * when all its languages are installed. Empty when none is. */
export function firstOcrLanguages(
  installed: readonly string[],
  lastUsed: string | null,
  interfaceLanguage: string | undefined,
): string[] {
  const ofInterface = CODE_OF[interfaceLanguage as AppLanguage] as string | undefined;
  const wanted = [lastUsed, ofInterface].find(
    (choice) => choice && missingOcrLanguages(choice, installed).length === 0,
  );
  if (wanted) return wanted.split("+");
  const fallback = defaultOcrLanguage(installed);
  return fallback === null ? [] : [fallback];
}

/** The codes of `language` (`eng+fra`) that `installed` does not have. */
export function missingOcrLanguages(language: string, installed: readonly string[]): string[] {
  const known = new Set(installed.map((code) => code.toLowerCase()));
  return language
    .split("+")
    .map((code) => code.trim())
    .filter((code) => code !== "" && !known.has(code.toLowerCase()));
}

/** `text` as a choice of languages (`slk+eng`) when the engine has them all,
 * else null. Null also for a text with no language. */
export function installedChoice(text: string, installed: readonly string[]): string | null {
  if (missingOcrLanguages(text, installed).length > 0) return null;
  const codes = text.split("+").map((code) => code.trim()).filter(Boolean);
  return codes.length === 0 ? null : codes.join("+");
}

/** The name of a language in the interface language, or its code. */
export function ocrLanguageName(code: string, locale: string): string {
  try {
    const names = new Intl.DisplayNames(locale, { type: "language", fallback: "none" });
    return names.of(code) ?? code;
  } catch {
    // A code such as `chi_sim` is no language tag.
    return code;
  }
}
