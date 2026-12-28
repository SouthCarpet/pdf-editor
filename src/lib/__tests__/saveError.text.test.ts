// Plan 177 A1, fix round 2, finding 3: the text of a failed command. Each
// test gives one error value and expects the exact text in English and in
// Slovak. The expected texts are literal, so a wrong message key or a raw
// cause word fails the test.
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "@/i18n";
import { commandErrorText } from "@/lib/saveError";

const LOCKED = {
  "en-GB": "The file is open in another program. Close it there, then try again.",
  sk: "Súbor je otvorený v inom programe. Zatvorte ho tam a skúste to znova.",
};
const DISK_FULL = {
  "en-GB": "The disk is full. Make space on the disk, or save to a different disk.",
  sk: "Disk je plný. Uvoľnite miesto na disku alebo uložte na iný disk.",
};
const ACCESS_DENIED = {
  "en-GB": "Windows refused access to this file or folder. It is read-only, or you do not have permission. To save, choose a different folder.",
  sk: "Windows odmietol prístup k tomuto súboru alebo priečinku. Je iba na čítanie, alebo na to nemáte právo. Na uloženie vyberte iný priečinok.",
};

const FIELD = {
  "en-GB": "The form field “Meno” on page 2",
  sk: "Pole formulára „Meno“ na strane 2",
};

describe.each(["en-GB", "sk"] as const)("the text of a failed command (%s)", (language) => {
  beforeEach(async () => {
    await i18n.changeLanguage(language);
  });

  it("names a lock for the error of a command", () => {
    const error = { key: "io_error", data: { detail: "file_locked" } };

    expect(commandErrorText(error)).toBe(LOCKED[language]);
  });

  it("names a full disk for the error of a command", () => {
    const error = { key: "io_error", data: { detail: "disk_full" } };

    expect(commandErrorText(error)).toBe(DISK_FULL[language]);
  });

  it("names a refused access for the error of a command", () => {
    const error = { key: "io_error", data: { detail: "access_denied" } };

    expect(commandErrorText(error)).toBe(ACCESS_DENIED[language]);
  });

  it("names the page and the cause of an OCR run that stopped at a page", () => {
    const cause = { key: "io_error", data: { detail: "disk_full" } };
    const page = { "en-GB": "OCR stopped at page 7.", sk: "OCR sa zastavilo na strane 7." };

    expect(commandErrorText({ key: "ocr_page_failed", data: { page: 7, cause } })).toBe(
      `${page[language]} ${DISK_FULL[language]}`,
    );
  });

  // Oracle: the Slovak and the English catalog, checked by hand. A name with
  // no value would show as an empty place.
  it("shows each value of a text with more than one", () => {
    const data = { field: "Meno", page: 2, letters: "ب" };
    const text = commandErrorText({ key: "flat_text_lost", data });

    expect(text).toContain(FIELD[language]);
    expect(text).toContain("(ب)");
  });
});

describe("the text of a failed command with no named cause", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
  });

  it("puts the text of Windows behind a sentence of the app", () => {
    const error = { key: "io_error", data: { detail: "the pipe is broken" } };

    expect(commandErrorText(error)).toBe(
      "Windows could not read or write a file: the pipe is broken",
    );
  });

  it("names the program that failed and keeps its words", () => {
    const data = { tool: "Ghostscript", exit_code: 1, stderr_tail: "Unrecoverable error" };

    expect(commandErrorText({ key: "sidecar_failed", data })).toBe(
      "Ghostscript stopped with an error. Unrecoverable error",
    );
  });

  it("gives the message of a key that has no value", () => {
    expect(commandErrorText({ key: "cancelled", data: {} })).toBe("Cancelled");
  });

  it("gives the message of a thrown error that is no command error", () => {
    expect(commandErrorText(new Error("the dialog did not open"))).toBe("the dialog did not open");
  });
});
