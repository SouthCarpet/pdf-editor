// Plan 177 A3 P1: dates and numbers use the language and country of the
// chosen UI language. Oracle: the CLDR formats of each locale, and the task
// file row "Date and number formats".
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import i18n from "@/i18n";
import { formatDecimal } from "@/i18n/format";
import { formatPrefillDate } from "@/components/workspace/prefill/prefillOffer";
import { formatBytes } from "@/components/tools/optimizeEstimate";

afterEach(async () => {
  await i18n.changeLanguage("en-GB");
});

const CHRISTMAS_EVE_EVE = new Date(2026, 11, 23, 12, 0).getTime();

describe("formats of the chosen language", () => {
  it("date_format_uses_language_and_country", () => {
    const dates = ["en-GB", "en-US", "sk"].map((language) =>
      formatPrefillDate(CHRISTMAS_EVE_EVE, language)
    );

    expect(dates).toEqual(["23/12/2026", "12/23/2026", "23. 12. 2026"]);
  });

  it.each([
    ["en-GB", "4.2 MB", "95.3"],
    ["sk", "4,2 MB", "95,3"],
  ])("writes sizes and numbers as %s does", async (language, size, number) => {
    await i18n.changeLanguage(language);

    expect([formatBytes(4_200_000), formatDecimal(95.3, 1)]).toEqual([size, number]);
  });
});

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "__tests__" || name === "test" ? [] : sources(path);
    return /\.tsx?$/.test(name) && !/\.(test|spec)\./.test(name) ? [path.replace(/\\/g, "/")] : [];
  });
}

// The class: every call that formats a date or a number for a locale.
const LOCALE_CALL = /(?:toLocale\w*String|Intl\.(?:DateTimeFormat|NumberFormat|RelativeTimeFormat))\(\s*([^,)]*)/g;

describe("the format calls of the app", () => {
  it("take the locale of the chosen language", () => {
    const calls = sources("src").flatMap((file) =>
      [...readFileSync(file, "utf8").matchAll(LOCALE_CALL)].map((match) => ({
        file,
        locale: match[1].trim(),
      }))
    );

    expect(calls.length).toBeGreaterThan(0);
    expect(calls.filter((call) => !/^(currentLocale\(|formatLocale\()/.test(call.locale))).toEqual([]);
  });
});
