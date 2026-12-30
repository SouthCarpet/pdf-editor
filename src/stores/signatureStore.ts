import { create } from "zustand";
import { commands, type SignatureKind, type SignatureRecord } from "@/bindings";
import { saveErrorText } from "@/lib/saveError";
import type { CommandError } from "@/lib/workFiles";

type BridgeResult<T> = { status: "ok"; data: T } | { status: "error"; error: CommandError };

/** A picture file that comes into the library. */
export interface ImportedPicture {
  path: string;
  name: string;
  kind: SignatureKind;
  /** Takes the white background out; null keeps the picture as it is. */
  tolerance: number | null;
}

/** The entry of the library, or the translated cause of the failure. */
export type StoredPicture = { ok: true; picture: SignatureRecord } | { ok: false; error: string };

export interface SignatureBridge {
  signatureList: () => Promise<BridgeResult<SignatureRecord[]>>;
  signatureImport: (picture: ImportedPicture) => Promise<BridgeResult<SignatureRecord>>;
  signatureCreateFromPngBytes: (
    bytes: number[],
    name: string,
    kind: SignatureKind
  ) => Promise<BridgeResult<SignatureRecord>>;
  signatureRename: (id: string, name: string) => Promise<BridgeResult<SignatureRecord>>;
  signatureDelete: (id: string) => Promise<BridgeResult<null>>;
}

interface SignatureState {
  /** Both kinds. Each panel shows its own. */
  items: SignatureRecord[];
  loading: boolean;
  /** The list was read at least once. */
  loaded: boolean;
  /** The translated cause of the last failure of a list, rename or delete. */
  error: string | null;
  load: () => Promise<void>;
  importPicture: (picture: ImportedPicture) => Promise<StoredPicture>;
  createFromPngBytes: (
    bytes: number[],
    name: string,
    kind: SignatureKind
  ) => Promise<StoredPicture>;
  rename: (id: string, name: string) => Promise<void>;
  /** True when the entry is gone. */
  remove: (id: string) => Promise<boolean>;
}

export function createSignatureStore(bridge: SignatureBridge) {
  return create<SignatureState>((set) => {
    /** The library stores the same picture once, so the answer can be an
     * entry that the list has. */
    function keep(result: BridgeResult<SignatureRecord>): StoredPicture {
      if (result.status === "error") return { ok: false, error: saveErrorText(result.error) };
      const picture = result.data;
      set(({ items }) => ({
        items: items.some((item) => item.id === picture.id) ? items : [picture, ...items],
      }));
      return { ok: true, picture };
    }

    return {
      items: [],
      loading: false,
      loaded: false,
      error: null,
      load: async () => {
        set({ loading: true, error: null });
        const result = await bridge.signatureList();
        if (result.status === "error") {
          set({ loading: false, error: saveErrorText(result.error) });
          return;
        }
        set({ items: result.data, loading: false, loaded: true });
      },
      importPicture: async (picture) => keep(await bridge.signatureImport(picture)),
      createFromPngBytes: async (bytes, name, kind) =>
        keep(await bridge.signatureCreateFromPngBytes(bytes, name, kind)),
      rename: async (id, name) => {
        set({ error: null });
        const result = await bridge.signatureRename(id, name);
        if (result.status === "error") {
          set({ error: saveErrorText(result.error) });
          return;
        }
        set((state) => ({
          items: state.items.map((item) => (item.id === id ? result.data : item)),
        }));
      },
      remove: async (id) => {
        set({ error: null });
        const result = await bridge.signatureDelete(id);
        if (result.status === "error") {
          set({ error: saveErrorText(result.error) });
          return false;
        }
        set((state) => ({ items: state.items.filter((item) => item.id !== id) }));
        return true;
      },
    };
  });
}

export const useSignatureStore = createSignatureStore({
  signatureList: () => commands.signatureList(),
  signatureImport: ({ path, name, kind, tolerance }) =>
    commands.signatureImport(path, name, kind, tolerance),
  signatureCreateFromPngBytes: (bytes, name, kind) =>
    commands.signatureCreateFromPngBytes(bytes, name, kind),
  signatureRename: (id, name) => commands.signatureRename(id, name),
  signatureDelete: (id) => commands.signatureDelete(id),
});
