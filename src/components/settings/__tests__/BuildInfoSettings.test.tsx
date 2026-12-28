// Plan 119: the About section shows the release version and runs the
// update check only behind the stored consent.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { isNoticeShown, useUpdateStore } from "@/stores/updateStore";

const {
  buildInfo,
  checkForUpdate,
  getUpdatePrefs,
  setUpdateCheckEnabled,
  setUpdateNoticeHidden,
  downloadUpdate,
  installUpdate,
} = vi.hoisted(() => ({
  buildInfo: vi.fn(),
  checkForUpdate: vi.fn(),
  getUpdatePrefs: vi.fn(),
  setUpdateCheckEnabled: vi.fn(),
  setUpdateNoticeHidden: vi.fn(),
  downloadUpdate: vi.fn(),
  installUpdate: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    buildInfo,
    checkForUpdate,
    getUpdatePrefs,
    setUpdateCheckEnabled,
    setUpdateNoticeHidden,
    downloadUpdate,
    installUpdate,
  },
}));

import { BuildInfoSettings, UpdatesSettings } from "../BuildInfoSettings";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { useDocuments } from "@/stores/documentStore";

/** The update section and About, as Settings shows them. */
function Sections() {
  return (
    <>
      <UpdatesSettings />
      <BuildInfoSettings />
    </>
  );
}

/** A stored answer of the user. */
function prefs(enabled: boolean) {
  return {
    status: "ok",
    data: { enabled, answered: true, skipped_version: null, notice_hidden: false },
  };
}

function release(status: string, latest: string | null, detail: string | null = null) {
  const tag = latest ? `v${latest}` : null;
  return { status, current_version: "0.1.0", latest_version: latest, tag, release_url: null, detail };
}

function install(status: string, detail: string | null = null) {
  return { status, version: "1.1.0", detail };
}

describe("BuildInfoSettings (About)", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    buildInfo.mockReset().mockResolvedValue({ version: "0.1.0", commit: "f8a068f39185", dirty: false });
    checkForUpdate.mockReset();
    getUpdatePrefs.mockReset();
    setUpdateCheckEnabled.mockReset();
    setUpdateNoticeHidden.mockReset();
    downloadUpdate.mockReset();
    installUpdate.mockReset();
    useCloseGuard.setState({ pending: null });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useUpdateStore.setState(useUpdateStore.getInitialState(), true);
  });

  it("shows the release version and the short commit", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(false));

    render(<Sections />);

    expect(await screen.findByText("0.1.0")).toBeInTheDocument();
    expect(screen.getByText(/f8a068f3/)).toBeInTheDocument();
  });

  it("with consent off makes no request on open and keeps the button disabled", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(false));

    render(<Sections />);

    expect(await screen.findByTestId("update-status")).toHaveTextContent("Update checks are off");
    expect(screen.getByRole("button", { name: "Check now" })).toBeDisabled();
    expect(checkForUpdate).not.toHaveBeenCalled();
  });

  it("with consent on checks once on open and names the latest version", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("up_to_date", "0.1.0"));

    render(<Sections />);

    expect(await screen.findByText("You have the latest version (0.1.0)")).toBeInTheDocument();
    expect(checkForUpdate).toHaveBeenCalledTimes(1);
  });

  it("shows a connection error differently from the latest version", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("connection_error", null, "dns error"));

    render(<Sections />);

    expect(await screen.findByText("Cannot reach GitHub: dns error")).toBeInTheDocument();
  });

  it("the button runs one more check", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));
    render(<Sections />);
    await screen.findByText("Version 1.1.0 is available on GitHub");

    await userEvent.click(screen.getByRole("button", { name: "Check now" }));

    await waitFor(() => expect(checkForUpdate).toHaveBeenCalledTimes(2));
  });

  it("shows no Update button while no newer release is known", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("up_to_date", "0.1.0"));

    render(<Sections />);
    await screen.findByText("You have the latest version (0.1.0)");

    expect(screen.queryByRole("button", { name: /Update to/ })).not.toBeInTheDocument();
  });

  it("Update downloads the checked tag, then starts the verified setup", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));
    downloadUpdate.mockResolvedValue(install("ready"));
    installUpdate.mockResolvedValue(install("started"));
    render(<Sections />);

    await userEvent.click(await screen.findByRole("button", { name: "Update to 1.1.0" }));

    await waitFor(() => expect(installUpdate).toHaveBeenCalledTimes(1));
    expect(downloadUpdate).toHaveBeenCalledWith("v1.1.0");
    expect(await screen.findByText("The setup is starting. PDF Editor closes now.")).toBeInTheDocument();
  });

  it("with unsaved work asks first and downloads only after the dialog", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));
    downloadUpdate.mockResolvedValue(install("ready"));
    installUpdate.mockResolvedValue(install("started"));
    useDocuments.getState().add({ id: "C:/a.pdf", path: "C:/a.pdf", pageCount: 1, dirty: true });
    render(<Sections />);

    await userEvent.click(await screen.findByRole("button", { name: "Update to 1.1.0" }));

    const pending = useCloseGuard.getState().pending;
    expect(pending).toMatchObject({ reason: "update", docIds: ["C:/a.pdf"] });
    expect(downloadUpdate).not.toHaveBeenCalled();

    act(() => {
      useDocuments.getState().markDirty("C:/a.pdf", false);
      pending?.answer("proceed");
    });

    await waitFor(() => expect(installUpdate).toHaveBeenCalledTimes(1));
    expect(downloadUpdate).toHaveBeenCalledTimes(1);
  });

  // Plan 177 A1, task 4: the Update button says what happens to unsaved work.
  it("update_button_text_mentions_unsaved_work", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));
    render(<Sections />);
    await screen.findByRole("button", { name: "Update to 1.1.0" });
    expect(screen.queryByText("Unsaved changes are saved or closed first.")).not.toBeInTheDocument();

    act(() => useDocuments.getState().add({ id: "C:/a.pdf", path: "C:/a.pdf", pageCount: 1, dirty: true }));

    expect(await screen.findByText("Unsaved changes are saved or closed first.")).toBeInTheDocument();
  });

  it("a refused download shows why and never starts a setup", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));
    downloadUpdate.mockResolvedValue({ status: "checksum_mismatch", version: null, detail: "x" });
    render(<Sections />);

    await userEvent.click(await screen.findByRole("button", { name: "Update to 1.1.0" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The setup does not match its SHA-256 sum. It was deleted and not started.",
    );
    expect(installUpdate).not.toHaveBeenCalled();
  });

  // Plan 177 A2, task 2 (spec 6.3): the header notice can be hidden for
  // good; About always shows the found version.
  it("dont_show_again_keeps_check_and_settings_line: About shows a hidden and a skipped update", async () => {
    getUpdatePrefs.mockResolvedValue({
      status: "ok",
      data: { enabled: true, answered: true, skipped_version: "1.1.0", notice_hidden: true },
    });
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));

    render(<Sections />);

    expect(await screen.findByText("Version 1.1.0 is available on GitHub")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Update to 1.1.0" })).toBeEnabled();
    expect(checkForUpdate).toHaveBeenCalledTimes(1);
  });

  it("show_notice_again_clears_hidden_flag", async () => {
    getUpdatePrefs.mockResolvedValue({
      status: "ok",
      data: { enabled: true, answered: true, skipped_version: null, notice_hidden: true },
    });
    setUpdateNoticeHidden.mockResolvedValue({ status: "ok", data: null });
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));
    render(<Sections />);
    const again = await screen.findByRole("button", { name: "Show the update notice again" });
    expect(isNoticeShown(useUpdateStore.getState())).toBe(false);

    await userEvent.click(again);

    await waitFor(() => expect(again).not.toBeInTheDocument());
    expect(setUpdateNoticeHidden).toHaveBeenCalledWith(false);
    expect(isNoticeShown(useUpdateStore.getState())).toBe(true);
  });

  it("shows no button for the notice while the notice is not hidden", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));

    render(<Sections />);
    await screen.findByText("Version 1.1.0 is available on GitHub");

    expect(screen.queryByRole("button", { name: "Show the update notice again" })).toBeNull();
  });

  it("shows a consent write error as an alert", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(false));
    setUpdateCheckEnabled.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "access denied" } },
    });
    render(<Sections />);
    const consent = await screen.findByRole("switch", { name: "Check GitHub for new versions" });
    await waitFor(() => expect(consent).toBeEnabled());

    await userEvent.click(consent);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The setting was not saved: Windows could not read or write a file: access denied",
    );
    expect(consent).not.toBeChecked();
  });

  it("lists the licences of the app, Fira Sans and the OCR parts in About", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(false));

    render(<Sections />);

    const about = await screen.findByRole("region", { name: "About PDF Editor" });
    expect(about).toHaveTextContent("PDF Editor: AGPL-3.0.");
    expect(about).toHaveTextContent(
      "Fira Sans: SIL Open Font License 1.1. Text: resources\\licenses\\FiraSans-OFL.txt in the install folder.",
    );
    expect(about).toHaveTextContent("RapidOCR: Apache-2.0. ONNX Runtime: MIT.");
  });

  it("puts About after Updates, so About is the last section", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(false));

    render(<Sections />);

    const sections = await screen.findAllByRole("region");
    expect(sections.map((section) => section.querySelector("h3")?.textContent)).toEqual([
      "Updates",
      "About PDF Editor",
    ]);
  });

  it("shows the checking state as text on the button, with no spinner", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockReturnValue(new Promise(() => {}));

    render(<Sections />);

    const button = await screen.findByRole("button", { name: "Checking…" });
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("aria-busy", "true");
    expect(button.querySelector("svg")).toBeNull();
  });

  it("shows the time of the last check next to its result", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("up_to_date", "0.1.0"));

    render(<Sections />);

    const status = await screen.findByTestId("update-status");
    await waitFor(() => expect(status).toHaveTextContent(/You have the latest version \(0\.1\.0\)\s*Checked /));
  });
});
