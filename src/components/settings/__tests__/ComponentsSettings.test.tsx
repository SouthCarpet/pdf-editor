// Plan 177 A3, P2: Settings, section Components. Oracle: step 5 of P2 and the
// rows of the brief "States and damaged input" and "UI".
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import type { OcrDownload, OcrLanguageOverview, OcrLanguageRow } from "@/bindings";

const fakes = vi.hoisted(() => ({
  listOcrLanguages: vi.fn(),
  listOcrBackends: vi.fn(),
  addOcrLanguage: vi.fn(),
  downloadOcrLanguage: vi.fn(),
  cancelJob: vi.fn(),
  libreofficeInstalled: vi.fn(),
  installLibreoffice: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: fakes }));
/** Fake of the Tauri channel: Rust sends through `onmessage`. */
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (value: number) => void = () => {};
  },
}));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { useComponentsStore } from "@/stores/componentsStore";
import { ComponentsSettings } from "../ComponentsSettings";

const ENGLISH: OcrLanguageRow = { code: "eng", name: "English", size: 15_400_601, source: "app" };
const FRENCH: OcrLanguageRow = { code: "fra", name: "Français", size: 3_972_885, source: null };

function languages(rows: OcrLanguageRow[], download_error: string | null = null) {
  const data: OcrLanguageOverview = { languages: rows, download_error };
  fakes.listOcrLanguages.mockResolvedValue({ status: "ok", data });
}

/** A download that the test ends itself. */
function openDownload() {
  let end: (result: OcrDownload) => void = () => {};
  fakes.downloadOcrLanguage.mockImplementation(
    () =>
      new Promise((resolve) => {
        end = (data) => resolve({ status: "ok", data });
      })
  );
  return {
    percent: (value: number) =>
      act(() => fakes.downloadOcrLanguage.mock.calls[0][2].onmessage(value)),
    end: (result: OcrDownload) => act(async () => end(result)),
  };
}

const row = (name: string) => screen.findByRole("listitem", { name });

async function renderSection() {
  render(<ComponentsSettings />);
  return row("English");
}

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  vi.clearAllMocks();
  resetFakeBridge();
  useComponentsStore.setState(useComponentsStore.getInitialState(), true);
  languages([ENGLISH, FRENCH]);
  fakes.listOcrBackends.mockResolvedValue([]);
  fakes.libreofficeInstalled.mockResolvedValue({ status: "ok", data: true });
  fakes.cancelJob.mockResolvedValue({ status: "ok", data: null });
});

describe("the list of OCR languages", () => {
  it("shows the name, the size, the state and the source of each language", async () => {
    languages([
      ENGLISH,
      { code: "deu", name: "Deutsch", size: 8_628_461, source: "downloaded" },
      { code: "lat", name: null, size: 500, source: "user" },
      FRENCH,
    ]);

    expect(await renderSection()).toHaveTextContent("English eng 15.4 MB Installed With the app");
    expect(await row("Deutsch")).toHaveTextContent("Deutsch deu 8.6 MB Installed Downloaded");
    expect(await row("lat")).toHaveTextContent("lat 500 B Installed Added by you");
    expect(await row("Français")).toHaveTextContent("Français fra 4 MB Not installed Install");
  });

  it("offers Install only for a language that is missing", async () => {
    const english = await renderSection();

    expect(within(english).queryByRole("button")).toBeNull();
    expect(
      within(await row("Français")).getByRole("button", { name: "Install Français" })
    ).toBeEnabled();
  });

  it("keeps the installed languages and names the fault when the download list is damaged", async () => {
    languages([ENGLISH], "expected value at line 1");

    await renderSection();

    expect(
      screen.getByText(
        "PDF Editor cannot download OCR languages: its list is damaged (expected value at line 1). The installed languages work."
      )
    ).toBeInTheDocument();
  });

  it("says that no language is installed", async () => {
    languages([FRENCH]);

    render(<ComponentsSettings />);

    expect(
      await screen.findByText("No OCR language is installed. OCR with Tesseract needs one.")
    ).toBeInTheDocument();
  });
});

describe("a download", () => {
  it("starts only after a click, shows the percent and ends as Installed", async () => {
    const user = userEvent.setup();
    const download = openDownload();
    await renderSection();
    expect(fakes.downloadOcrLanguage).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Install Français" }));
    download.percent(43);

    const french = await row("Français");
    expect(french).toHaveTextContent("Downloading, 43%");
    expect(within(french).getByRole("progressbar")).toHaveAttribute("aria-valuenow", "43");
    expect(fakes.downloadOcrLanguage.mock.calls[0].slice(0, 2)).toEqual([
      "fra",
      "ocr-language-fra",
    ]);

    languages([ENGLISH, { ...FRENCH, source: "downloaded" }]);
    await download.end({ status: "installed", detail: null });

    await waitFor(() => expect(french).toHaveTextContent("Installed Downloaded"));
    expect(within(french).queryByRole("progressbar")).toBeNull();
    expect(screen.getByRole("status")).toHaveTextContent("Français is installed.");
  });

  it("can be cancelled and is Not installed again", async () => {
    const user = userEvent.setup();
    const download = openDownload();
    await renderSection();
    await user.click(screen.getByRole("button", { name: "Install Français" }));

    await user.click(screen.getByRole("button", { name: "Cancel the download of Français" }));
    expect(fakes.cancelJob).toHaveBeenCalledWith("ocr-language-fra");
    await download.end({ status: "cancelled", detail: null });

    const french = await row("Français");
    expect(french).toHaveTextContent("Not installed");
    expect(screen.getByRole("status")).toHaveTextContent("The download of Français was cancelled.");
    expect(within(french).getByRole("button", { name: "Install Français" })).toHaveFocus();
  });

  it("goes on when the user leaves Settings and comes back", async () => {
    const user = userEvent.setup();
    const download = openDownload();
    const first = render(<ComponentsSettings />);
    await user.click(await screen.findByRole("button", { name: "Install Français" }));
    first.unmount();
    download.percent(70);

    render(<ComponentsSettings />);

    expect(await row("Français")).toHaveTextContent("Downloading, 70%");
  });

  it.each([
    ["not_found", null, "The file is not on GitHub yet. Try again later."],
    ["download_failed", "reset", "The download did not finish: reset"],
    ["wrong_file", "SHA-256", "GitHub sent another file than PDF Editor expects. It is deleted."],
    [
      "disk_error",
      "disk_full",
      "The file was not saved. The disk is full. Make space on the disk, or save to a different disk.",
    ],
  ] as const)("says why it failed: %s", async (status, detail, text) => {
    const user = userEvent.setup();
    const download = openDownload();
    await renderSection();
    await user.click(screen.getByRole("button", { name: "Install Français" }));

    await download.end({ status, detail });

    const french = await row("Français");
    expect(french).toHaveTextContent(text);
    expect(french).not.toHaveTextContent("404");
    expect(screen.getByRole("status")).toHaveTextContent("Français was not installed.");
    expect(within(french).getByRole("button", { name: "Install Français" })).toBeEnabled();

    await user.click(within(french).getByRole("button", { name: /tessdata_best/ }));
    expect(fakeBridge.openWebPage).toHaveBeenCalledWith(
      "https://github.com/tesseract-ocr/tessdata_best"
    );
  });
});

describe("a language file of the user", () => {
  it("is added and the list is read again", async () => {
    const user = userEvent.setup();
    fakeBridge.pickPaths.mockResolvedValue(["C:\\files\\fra.traineddata"]);
    fakes.addOcrLanguage.mockResolvedValue({ status: "ok", data: "fra" });
    await renderSection();
    languages([ENGLISH, { ...FRENCH, source: "user" }]);

    await user.click(screen.getByRole("button", { name: "Add language file" }));

    expect(fakes.addOcrLanguage).toHaveBeenCalledWith("C:\\files\\fra.traineddata");
    expect(await row("Français")).toHaveTextContent("Installed Added by you");
    expect(screen.getByRole("status")).toHaveTextContent("Français is installed.");
  });

  it("that is no language file gives the reason with the name of the file", async () => {
    const user = userEvent.setup();
    fakeBridge.pickPaths.mockResolvedValue(["C:\\files\\eng+deu.traineddata"]);
    fakes.addOcrLanguage.mockResolvedValue({
      status: "error",
      error: { key: "ocr_language_file", data: { detail: "eng+deu.traineddata" } },
    });
    await renderSection();

    await user.click(screen.getByRole("button", { name: "Add language file" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "eng+deu.traineddata is not a language file of Tesseract."
    );
  });

  it("is not asked for when the user closes the file dialog", async () => {
    const user = userEvent.setup();
    await renderSection();

    await user.click(screen.getByRole("button", { name: "Add language file" }));

    expect(fakes.addOcrLanguage).not.toHaveBeenCalled();
  });
});

describe("LibreOffice", () => {
  const libreOffice = () => row("LibreOffice");

  it("shows Installed and no button when it is there", async () => {
    await renderSection();

    await waitFor(async () => expect(await libreOffice()).toHaveTextContent(/ Installed$/));
    expect(within(await libreOffice()).queryByRole("button")).toBeNull();
  });

  it("is installed after a click and not before it", async () => {
    const user = userEvent.setup();
    fakes.libreofficeInstalled.mockResolvedValue({ status: "ok", data: false });
    let end: (value: unknown) => void = () => {};
    fakes.installLibreoffice.mockImplementation(() => new Promise((resolve) => (end = resolve)));
    render(<ComponentsSettings />);
    const install = await screen.findByRole("button", { name: "Install LibreOffice" });
    expect(await libreOffice()).toHaveTextContent("Not installed");
    expect(fakes.installLibreoffice).not.toHaveBeenCalled();

    await user.click(install);
    expect(await libreOffice()).toHaveTextContent("Installing. This can take several minutes.");
    expect(install).toBeDisabled();
    await act(async () => end({ status: "ok", data: { status: "installed", detail: null } }));

    expect(await libreOffice()).toHaveTextContent(/ Installed$/);
    expect(screen.getByRole("status")).toHaveTextContent("LibreOffice is installed.");
  });

  it.each([
    ["no_winget", null, "This Windows has no winget."],
    ["start_failed", "Access is denied.", "winget did not start: Access is denied."],
    ["failed", "-1978335212", "winget ended with code -1978335212."],
  ])("says why it failed and links to the official page: %s", async (status, detail, text) => {
    const user = userEvent.setup();
    fakes.libreofficeInstalled.mockResolvedValue({ status: "ok", data: false });
    fakes.installLibreoffice.mockResolvedValue({ status: "ok", data: { status, detail } });
    render(<ComponentsSettings />);

    await user.click(await screen.findByRole("button", { name: "Install LibreOffice" }));

    const office = await libreOffice();
    expect(office).toHaveTextContent(text);
    expect(screen.getByRole("status")).toHaveTextContent("LibreOffice was not installed.");
    await user.click(within(office).getByRole("button", { name: /libreoffice\.org/ }));
    expect(fakeBridge.openWebPage).toHaveBeenCalledWith(
      "https://www.libreoffice.org/download/download-libreoffice/"
    );
  });
});

it("changes to Slovak with the language of the app", async () => {
  await renderSection();

  await act(() => i18n.changeLanguage("sk"));

  expect(await row("English")).toHaveTextContent("Nainštalovaný S aplikáciou");
  expect(await row("Français")).toHaveTextContent("Nenainštalovaný");
});
