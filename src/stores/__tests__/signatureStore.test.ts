import { describe, expect, it, vi } from "vitest";
import "@/i18n";
import type { SignatureRecord } from "@/bindings";
import { createSignatureStore, type SignatureBridge } from "../signatureStore";

const SAVED: SignatureRecord = {
  id: "signature-1",
  name: "Môj podpis",
  kind: "signature",
  file_path: "A:\\signatures\\signature-1.png",
  width: 300,
  height: 100,
};

function fakeBridge(): SignatureBridge {
  return {
    signatureList: vi.fn().mockResolvedValue({ status: "ok", data: [SAVED] }),
    signatureImport: vi.fn().mockResolvedValue({ status: "ok", data: SAVED }),
    signatureCreateFromPngBytes: vi.fn().mockResolvedValue({ status: "ok", data: SAVED }),
    signatureRename: vi.fn().mockImplementation(async (_id: string, name: string) => ({
      status: "ok",
      data: { ...SAVED, name },
    })),
    signatureDelete: vi.fn().mockResolvedValue({ status: "ok", data: null }),
  };
}

describe("signatureStore", () => {
  it("loads the saved library through the signature bridge", async () => {
    const bridge = fakeBridge();
    const store = createSignatureStore(bridge);

    await store.getState().load();

    expect(store.getState().items).toEqual([SAVED]);
    expect(bridge.signatureList).toHaveBeenCalledOnce();
  });

  it("adds a newly drawn PNG to the front of the library", async () => {
    const bridge = fakeBridge();
    const store = createSignatureStore(bridge);

    const created = await store.getState().createFromPngBytes(
      [137, 80, 78, 71],
      "Môj podpis",
      "signature",
    );

    expect(created).toEqual({ ok: true, picture: SAVED });
    expect(store.getState().items).toEqual([SAVED]);
    expect(bridge.signatureCreateFromPngBytes).toHaveBeenCalledWith(
      [137, 80, 78, 71],
      "Môj podpis",
      "signature",
    );
  });

  // Call 17: the library gives back the entry that exists.
  it("shows a picture once when the library had it", async () => {
    const store = createSignatureStore(fakeBridge());
    await store.getState().load();

    const stored = await store.getState().importPicture({
      path: "A:\\pictures\\again.png",
      name: "Again",
      kind: "signature",
      tolerance: null,
    });

    expect(stored).toEqual({ ok: true, picture: SAVED });
    expect(store.getState().items).toEqual([SAVED]);
  });

  it("says in plain words that the list is damaged", async () => {
    const bridge = fakeBridge();
    vi.mocked(bridge.signatureList).mockResolvedValue({
      status: "error",
      error: { key: "library_damaged", data: null },
    });
    const store = createSignatureStore(bridge);

    await store.getState().load();

    expect(store.getState().error).toContain("The list of saved signatures and stamps is damaged");
  });

  it("keeps the entry in the list when the delete fails", async () => {
    const bridge = fakeBridge();
    vi.mocked(bridge.signatureDelete).mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    const store = createSignatureStore(bridge);
    await store.getState().load();

    const isGone = await store.getState().remove(SAVED.id);

    expect(isGone).toBe(false);
    expect(store.getState().items).toEqual([SAVED]);
    expect(store.getState().error).toContain("The file is open in another program.");
  });

  it("renames and deletes records only after the bridge succeeds", async () => {
    const bridge = fakeBridge();
    const store = createSignatureStore(bridge);
    await store.getState().load();

    await store.getState().rename(SAVED.id, "Faktúry");
    expect(store.getState().items[0].name).toBe("Faktúry");

    await store.getState().remove(SAVED.id);
    expect(store.getState().items).toEqual([]);
  });
});
