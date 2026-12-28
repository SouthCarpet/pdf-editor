// Plan 177 A1, fix round 2, finding 3: the text of a failed command. Each
// test gives one error value and expects the exact text in English and in
// Slovak. The expected texts are literal, so a wrong message key or a raw
// cause word fails the test.
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "@/i18n";
import { commandErrorDetail, commandErrorText, keyedErrorText } from "@/lib/saveError";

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

  it("names a lock for a key and a detail that came as two fields", () => {
    expect(keyedErrorText("io_error", "file_locked")).toBe(LOCKED[language]);
  });

  it("names the page and the cause of an OCR run that stopped at a page", () => {
    const cause = { key: "io_error", data: { detail: "disk_full" } };
    const page = { "en-GB": "OCR stopped at page 7.", sk: "OCR sa zastavilo na strane 7." };

    expect(commandErrorText({ key: "ocr_page_failed", data: { page: 7, cause } })).toBe(
      `${page[language]} ${DISK_FULL[language]}`,
    );
  });

  it("names a lock for a panel that shows the detail alone", () => {
    const error = { key: "io_error", data: { detail: "file_locked" } };

    expect(commandErrorDetail(error)).toBe(LOCKED[language]);
  });
});

describe("the text of a failed command with no named cause", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
  });

  it("puts the detail into the message of an I/O error with another cause", () => {
    expect(keyedErrorText("io_error", "the pipe is broken")).toBe("I/O error: the pipe is broken");
  });

  it("puts the detail into the message of a key that names a feature", () => {
    expect(keyedErrorText("unimplemented", "PDF/A-4")).toBe("Not yet implemented: PDF/A-4");
  });

  it("gives the message of a key that has no detail", () => {
    expect(keyedErrorText("cancelled", null)).toBe("Cancelled");
  });

  it("gives the detail alone to a panel that shows the detail", () => {
    const error = { key: "invalid_argument", data: { detail: "page 9 not found" } };

    expect(commandErrorDetail(error)).toBe("page 9 not found");
  });

  it("gives the message of the key to a panel when the error has no detail", () => {
    const error = { key: "password_required", data: {} };

    expect(commandErrorDetail(error)).toBe(
      "This PDF opens only with a password. Enter it in the Unlock tool, then use the new file.",
    );
  });

  it("gives the message of a thrown error that is no command error", () => {
    expect(commandErrorText(new Error("the dialog did not open"))).toBe("the dialog did not open");
  });
});
