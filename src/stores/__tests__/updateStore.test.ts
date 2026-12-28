import { beforeEach, describe, expect, it, vi } from "vitest";

const { checkForUpdate, getUpdatePrefs, setUpdateCheckEnabled, downloadUpdate } =
  vi.hoisted(() => ({
    checkForUpdate: vi.fn(),
    getUpdatePrefs: vi.fn(),
    setUpdateCheckEnabled: vi.fn(),
    downloadUpdate: vi.fn(),
  }));

vi.mock("@/bindings", () => ({
  commands: { checkForUpdate, getUpdatePrefs, setUpdateCheckEnabled, downloadUpdate },
}));

import type { UpdateCheck } from "@/bindings";
import { useUpdateStore } from "../updateStore";
import { useCloseGuard } from "../closeGuardStore";
import { useDocuments } from "../documentStore";

/** A stored answer of the user. */
function prefs(enabled: boolean) {
  return {
    status: "ok",
    data: { enabled, answered: true, skipped_version: null, notice_hidden: false },
  };
}

function release(status: string, latest: string | null = null, detail: string | null = null) {
  return { status, current_version: "0.1.0", latest_version: latest, release_url: null, detail };
}

describe("updateStore", () => {
  beforeEach(() => {
    checkForUpdate.mockReset();
    getUpdatePrefs.mockReset();
    setUpdateCheckEnabled.mockReset();
    useUpdateStore.setState({
      enabled: null,
      answered: false,
      consentError: null,
      savingConsent: false,
      result: null,
      checking: false,
      checkedAt: null,
      updateFlag: false,
      startRequested: false,
    });
  });

  it("makes no request at start, on About or on the button while consent is off", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(false));

    await useUpdateStore.getState().check("start");
    await useUpdateStore.getState().check("about");
    await useUpdateStore.getState().check("manual");

    expect(checkForUpdate).not.toHaveBeenCalled();
  });

  /** Controller call 7: the default is on, but the user has not answered. */
  it("runs only a manual check while the first-start question is open", async () => {
    getUpdatePrefs.mockResolvedValue({
      status: "ok",
      data: { enabled: true, answered: false, skipped_version: null, notice_hidden: false },
    });
    checkForUpdate.mockResolvedValue(release("up_to_date", "0.1.0"));

    await useUpdateStore.getState().check("start");
    await useUpdateStore.getState().check("about");
    expect(checkForUpdate).not.toHaveBeenCalled();

    await useUpdateStore.getState().check("manual");
    expect(checkForUpdate).toHaveBeenCalledTimes(1);
  });

  it("makes no request when the consent cannot be read", async () => {
    getUpdatePrefs.mockRejectedValue(new Error("ipc down"));

    await useUpdateStore.getState().check("about");

    expect(checkForUpdate).not.toHaveBeenCalled();
    expect(useUpdateStore.getState().enabled).toBe(false);
  });

  it("makes exactly one request at start even when the start effect runs twice", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("up_to_date", "0.1.0"));

    await useUpdateStore.getState().check("start");
    await useUpdateStore.getState().check("start");

    expect(checkForUpdate).toHaveBeenCalledTimes(1);
  });

  it("stays silent when the start check is offline", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("connection_error", null, "dns error"));

    await useUpdateStore.getState().check("start");

    expect(useUpdateStore.getState()).toMatchObject({
      result: null,
      checkedAt: null,
      updateFlag: false,
    });
  });

  it("marks a newer release found at start with the update flag only", async () => {
    getUpdatePrefs.mockResolvedValue(prefs(true));
    checkForUpdate.mockResolvedValue(release("available", "1.1.0"));

    await useUpdateStore.getState().check("start");

    expect(useUpdateStore.getState().updateFlag).toBe(true);
    expect(useUpdateStore.getState().result).toBeNull();
  });

  it("keeps a 403 answer from the About check as a response error", async () => {
    useUpdateStore.setState({ enabled: true, answered: true });
    checkForUpdate.mockResolvedValue(release("response_error", null, "HTTP 403"));

    await useUpdateStore.getState().check("about");

    expect(useUpdateStore.getState().result?.status).toBe("response_error");
    expect(useUpdateStore.getState().result?.detail).toBe("HTTP 403");
  });

  it("turns a failed IPC call on the button into a connection error", async () => {
    useUpdateStore.setState({ enabled: true, answered: true });
    checkForUpdate.mockRejectedValue(new Error("ipc down"));

    await useUpdateStore.getState().check("manual");

    expect(useUpdateStore.getState().result).toMatchObject({
      status: "connection_error",
      detail: "ipc down",
    });
  });

  it("shows a write error of the consent and keeps the old value", async () => {
    useUpdateStore.setState({ enabled: false });
    setUpdateCheckEnabled.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "write settings.json: access denied" } },
    });

    await useUpdateStore.getState().setEnabled(true);

    expect(useUpdateStore.getState().enabled).toBe(false);
    expect(useUpdateStore.getState().consentError).toBe(
      "Windows could not read or write a file: write settings.json: access denied",
    );
    expect(checkForUpdate).not.toHaveBeenCalled();
  });

  it("checks once right after the user turns consent on", async () => {
    useUpdateStore.setState({ enabled: false });
    setUpdateCheckEnabled.mockResolvedValue({ status: "ok", data: null });
    checkForUpdate.mockResolvedValue(release("up_to_date", "0.1.0"));

    await useUpdateStore.getState().setEnabled(true);

    expect(useUpdateStore.getState().enabled).toBe(true);
    expect(checkForUpdate).toHaveBeenCalledTimes(1);
  });
});

// Plan 177 A1, task 4 (spec 6.3 and 6.8, R14): before an update starts,
// the close dialog lists the unsaved documents. With none, nothing asks.
describe("updateStore update guard", () => {
  beforeEach(() => {
    downloadUpdate.mockReset();
    useCloseGuard.setState({ pending: null });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useUpdateStore.setState({
      result: { ...release("available", "1.2.0"), tag: "v1.2.0" } as UpdateCheck,
      installPhase: "idle",
      installResult: null,
    });
  });

  it("update_with_no_unsaved_starts_at_once", async () => {
    useDocuments.getState().add({ id: "A:\\docs\\a.pdf", path: "A:\\docs\\a.pdf", pageCount: 1, dirty: false });
    downloadUpdate.mockResolvedValue({ status: "ready", version: "1.2.0", detail: null });

    const ready = await useUpdateStore.getState().downloadUpdate();

    expect(ready).toBe(true);
    expect(downloadUpdate).toHaveBeenCalledWith("v1.2.0");
    expect(useCloseGuard.getState().pending).toBeNull();
  });

  it("asks with the update reason and every unsaved document before the download", async () => {
    useDocuments.getState().add({ id: "A:\\docs\\a.pdf", path: "A:\\docs\\a.pdf", pageCount: 1, dirty: true });
    useDocuments.getState().add({ id: "A:\\docs\\b.pdf", path: "A:\\docs\\b.pdf", pageCount: 1, dirty: true });

    const ready = useUpdateStore.getState().downloadUpdate();

    expect(useCloseGuard.getState().pending).toMatchObject({
      reason: "update",
      docIds: ["A:\\docs\\a.pdf", "A:\\docs\\b.pdf"],
    });
    expect(downloadUpdate).not.toHaveBeenCalled();
    useCloseGuard.getState().dismiss();
    await expect(ready).resolves.toBe(false);
    expect(downloadUpdate).not.toHaveBeenCalled();
  });
});
