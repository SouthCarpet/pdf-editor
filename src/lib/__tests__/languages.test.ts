// Plan 177 A3 P1: the language table and the choice of the first language.
// Oracle: task file `2026-12-20-pdf-editor-1.2.0-a3.md`, controller calls 2
// to 4, and the own names of its "Interfaces produced" line.
import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  availableLanguages,
  formatLocale,
  LANGUAGES,
  resolveFirstLanguage,
  type AppLanguage,
  type FirstLanguageSources,
} from "@/lib/languages";

const ALL: readonly AppLanguage[] = LANGUAGES.map((language) => language.code);
const SHIPPED: readonly AppLanguage[] = ["en-GB", "en-US", "sk"];

describe("LANGUAGES", () => {
  it("language_names_show_in_own_language", () => {
    expect(LANGUAGES.map(({ code, name }) => [code, name])).toEqual([
      ["en-GB", "English (UK)"],
      ["en-US", "English (US)"],
      ["sk", "Slovenčina"],
      ["cs", "Čeština"],
      ["fr", "Français"],
      ["de", "Deutsch"],
      ["it", "Italiano"],
      ["pl", "Polski"],
      ["es", "Español"],
      ["pt", "Português"],
    ]);
  });

  it("rust_and_ui_language_codes_are_equal", () => {
    const rust = readFileSync("src-tauri/src/persistence/settings.rs", "utf8");
    const list = rust.match(/pub const START_LANGUAGES: \[&str; 10\] = \[([^\]]*)\];/)?.[1] ?? "";

    expect([...list.matchAll(/"([^"]+)"/g)].map((match) => match[1])).toEqual(ALL);
  });
});

describe("availableLanguages", () => {
  it("offers exactly the languages that have a catalog folder", () => {
    const folders = readdirSync("src/locales");

    expect(availableLanguages().map((language) => language.code)).toEqual(
      ALL.filter((code) => folders.includes(code))
    );
  });

  it("leaves out a language with no folder and keeps the table order", () => {
    expect(availableLanguages(["sk", "en-GB"]).map((language) => language.name)).toEqual([
      "English (UK)",
      "Slovenčina",
    ]);
  });
});

interface Case extends FirstLanguageSources {
  behaviour: string;
  expected: AppLanguage;
  folders?: readonly AppLanguage[];
}

const nothing = { stored: null, startLanguage: null, browser: [] as string[] };

const CASES: Case[] = [
  { ...nothing, behaviour: "no source at all", expected: "en-GB" },
  { ...nothing, behaviour: "a stored choice wins", stored: "sk", startLanguage: "en-US", browser: ["de-DE"], expected: "sk" },
  { ...nothing, behaviour: "old en, German browser", stored: "en", browser: ["de-DE"], expected: "en-GB" },
  { ...nothing, behaviour: "old en, American browser", stored: "en", browser: ["en-US"], expected: "en-US" },
  { ...nothing, behaviour: "old en, British browser", stored: "en", browser: ["en-GB"], expected: "en-GB" },
  { ...nothing, behaviour: "setup choice before browser", startLanguage: "sk", browser: ["de-DE"], expected: "sk" },
  { ...nothing, behaviour: "setup choice with no folder", startLanguage: "de", browser: ["sk-SK"], expected: "en-GB" },
  { ...nothing, behaviour: "setup choice once its folder ships", startLanguage: "de", browser: ["sk-SK"], folders: ALL, expected: "de" },
  { ...nothing, behaviour: "unknown setup code counts as absent", startLanguage: "xx", browser: ["sk-SK"], expected: "sk" },
  { ...nothing, behaviour: "unknown stored code is skipped", stored: "zz", browser: ["sk"], expected: "sk" },
  { ...nothing, behaviour: "stored code with no folder is skipped", stored: "de", browser: ["sk"], expected: "sk" },
  { ...nothing, behaviour: "browser language with a country", browser: ["sk-SK"], expected: "sk" },
  { ...nothing, behaviour: "American browser", browser: ["en-US"], expected: "en-US" },
  { ...nothing, behaviour: "any other English is British", browser: ["en-AU"], expected: "en-GB" },
  { ...nothing, behaviour: "a foreign first entry is passed over", browser: ["ru-RU", "sk"], expected: "sk" },
  { ...nothing, behaviour: "browser language with no folder", browser: ["de-DE", "sk"], expected: "en-GB" },
  { ...nothing, behaviour: "browser language once its folder ships", browser: ["pt-BR"], folders: ALL, expected: "pt" },
];

describe("resolveFirstLanguage", () => {
  it.each(CASES)("$behaviour gives $expected", ({ folders = SHIPPED, expected, ...sources }) => {
    expect(resolveFirstLanguage(sources, folders)).toBe(expected);
  });
});

describe("formatLocale", () => {
  it.each([
    ["en-GB", "en-GB"],
    ["en-US", "en-US"],
    ["sk", "sk-SK"],
    ["cs", "cs-CZ"],
    ["fr", "fr-FR"],
    ["de", "de-DE"],
    ["it", "it-IT"],
    ["pl", "pl-PL"],
    ["es", "es-ES"],
    ["pt", "pt-PT"],
  ])("formats %s as %s", (language, locale) => {
    expect(formatLocale(language)).toBe(locale);
  });

  it("formats an unknown or missing language as en-GB", () => {
    expect([formatLocale(undefined), formatLocale("en")]).toEqual(["en-GB", "en-GB"]);
  });
});

// Plan 177 A4, fix round 1, L2 and L3: the Slovak plural forms of two texts.
// Oracle: the words of the fix note.
describe("the Slovak texts of OCR and of the font list", () => {
  const sk = JSON.parse(readFileSync("src/locales/sk/common.json", "utf8"));

  it("say skeny for more than one page that is no scan", () => {
    expect(sk.ocr_result.skipped_few).toBe("Preskočené {{count}} strany, ktoré majú text alebo nie sú skeny.");
    expect(sk.ocr_result.skipped_other).toBe("Preskočených {{count}} strán, ktoré majú text alebo nie sú skeny.");
  });

  it("count the hidden fonts with no Czech form", () => {
    expect(sk.font_picker.hidden_other).toBe(
      "Nezobrazuje sa {{count}} nainštalovaných druhov písma. Formát ich súboru alebo ich licencia nedovoľuje vložiť ich do PDF.",
    );
  });
});
