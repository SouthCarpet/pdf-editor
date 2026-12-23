// The UI languages of the app (plan 177 A3 P1) and the choice of the first
// one. The codes equal `START_LANGUAGES` in `persistence/settings.rs`; a test
// compares them.

/** `name` is the own name of the language; `locale` is the language and
 * country that dates and numbers use. */
export const LANGUAGES = [
  { code: "en-GB", name: "English (UK)", locale: "en-GB" },
  { code: "en-US", name: "English (US)", locale: "en-US" },
  { code: "sk", name: "Slovenčina", locale: "sk-SK" },
  { code: "cs", name: "Čeština", locale: "cs-CZ" },
  { code: "fr", name: "Français", locale: "fr-FR" },
  { code: "de", name: "Deutsch", locale: "de-DE" },
  { code: "it", name: "Italiano", locale: "it-IT" },
  { code: "pl", name: "Polski", locale: "pl-PL" },
  { code: "es", name: "Español", locale: "es-ES" },
  { code: "pt", name: "Português", locale: "pt-PT" },
] as const;

export type AppLanguage = (typeof LANGUAGES)[number]["code"];

export interface Language {
  code: AppLanguage;
  name: string;
}

/** The language of the source catalog, and the one of last resort. */
export const DEFAULT_LANGUAGE = "en-GB" satisfies AppLanguage;

/** The language code of each catalog folder that the build holds. */
const FOLDERS: readonly string[] = Object.keys(
  import.meta.glob("../locales/*/*.json", { eager: true })
).map((path) => path.split("/").at(-2) ?? "");

/** The languages that can be chosen: those with a catalog folder. */
export function availableLanguages(folders: readonly string[] = FOLDERS): readonly Language[] {
  return LANGUAGES.filter((language) => folders.includes(language.code));
}

function knownCode(value: unknown): AppLanguage | null {
  return LANGUAGES.find((language) => language.code === value)?.code ?? null;
}

/** The app language of a browser tag: `sk-SK` is `sk`, `en-AU` is en-GB. */
function fromTag(tag: string): AppLanguage | null {
  const primary = tag.split("-")[0];
  return knownCode(tag) ?? knownCode(primary === "en" ? DEFAULT_LANGUAGE : primary);
}

/** A stored value as a language that this build can show. 1.1.0 stored `en`,
 * which follows the browser into one of the two English catalogs. */
export function storedLanguage(
  value: unknown,
  browser: readonly string[],
  folders: readonly string[] = FOLDERS
): AppLanguage | null {
  const english = browser[0] === "en-US" ? "en-US" : DEFAULT_LANGUAGE;
  const code = knownCode(value === "en" ? english : value);
  return code !== null && folders.includes(code) ? code : null;
}

export interface FirstLanguageSources {
  /** The stored choice of the user, as it was read. */
  stored: unknown;
  /** `start_language` of `settings.json`, which the setup wrote. */
  startLanguage: string | null;
  /** The languages of the browser, the preferred one first. */
  browser: readonly string[];
}

/** The stored choice, then the setup, then the browser, then en-GB. A known
 * language with no folder yet gives en-GB and does not fall further. */
export function resolveFirstLanguage(
  { stored, startLanguage, browser }: FirstLanguageSources,
  folders: readonly string[] = FOLDERS
): AppLanguage {
  const choice = storedLanguage(stored, browser, folders);
  if (choice !== null) return choice;
  const wanted =
    knownCode(startLanguage) ??
    browser.map(fromTag).find((code) => code !== null) ??
    DEFAULT_LANGUAGE;
  return folders.includes(wanted) ? wanted : DEFAULT_LANGUAGE;
}

/** The language and country of `language`, for dates and numbers. */
export function formatLocale(language: string | undefined): string {
  return LANGUAGES.find((entry) => entry.code === language)?.locale ?? DEFAULT_LANGUAGE;
}
