// The OCR languages of an engine. Rust gives the installed ones
// (`listOcrBackends`); no screen has its own list (plan 177 A3).

/** English when it is installed, else the first installed language, else null. */
export function defaultOcrLanguage(installed: readonly string[]): string | null {
  return installed.find((code) => code.toLowerCase() === "eng") ?? installed[0] ?? null;
}

/** The codes of `language` (`eng+fra`) that `installed` does not have. */
export function missingOcrLanguages(language: string, installed: readonly string[]): string[] {
  const known = new Set(installed.map((code) => code.toLowerCase()));
  return language
    .split("+")
    .map((code) => code.trim())
    .filter((code) => code !== "" && !known.has(code.toLowerCase()));
}
