import { create } from "zustand";
import { commands, type SignatureKind, type SignatureRecord } from "@/bindings";
import { saveErrorText } from "@/lib/saveError";
import type { CommandError } from "@/lib/workFiles";

type BridgeResult<T> =
  | { status: "ok"; data: T }
  | { status: "error"; error: CommandError };

export interface SignatureBridge {
  signatureList: () => Promise<BridgeResult<SignatureRecord[]>>;
  signatureImport: (
    path: string,
    kind: SignatureKind,
  ) => Promise<BridgeResult<SignatureRecord>>;
  signatureCreateFromPngBytes: (
    bytes: number[],
    name: string,
    kind: SignatureKind,
  ) => Promise<BridgeResult<SignatureRecord>>;
  signatureRename: (id: string, name: string) => Promise<BridgeResult<SignatureRecord>>;
  signatureDelete: (id: string) => Promise<BridgeResult<null>>;
}

interface SignatureState {
  /** Both kinds. Each panel shows its own. */
  items: SignatureRecord[];
  loading: boolean;
  /** The translated cause of the last failure. */
  error: string | null;
  load: () => Promise<void>;
  importPath: (path: string, kind: SignatureKind) => Promise<SignatureRecord | null>;
  createFromPngBytes: (
    bytes: number[],
    name: string,
    kind: SignatureKind,
  ) => Promise<SignatureRecord | null>;
  rename: (id: string, name: string) => Promise<void>;
  /** True when the entry is gone. */
  remove: (id: string) => Promise<boolean>;
}

/** The library stores the same picture once, so `stored` can be an entry that
 * the list has. */
function withStored(items: SignatureRecord[], stored: SignatureRecord): SignatureRecord[] {
  return items.some((item) => item.id === stored.id) ? items : [stored, ...items];
}

export function createSignatureStore(bridge: SignatureBridge) {
  return create<SignatureState>((set) => ({
    items: [],
    loading: false,
    error: null,
    load: async () => {
      set({ loading: true, error: null });
      const result = await bridge.signatureList();
      if (result.status === "error") {
        set({ loading: false, error: saveErrorText(result.error) });
        return;
      }
      set({ items: result.data, loading: false });
    },
    importPath: async (path, kind) => {
      set({ error: null });
      const result = await bridge.signatureImport(path, kind);
      if (result.status === "error") {
        set({ error: saveErrorText(result.error) });
        return null;
      }
      set((state) => ({ items: withStored(state.items, result.data) }));
      return result.data;
    },
    createFromPngBytes: async (bytes, name, kind) => {
      set({ error: null });
      const result = await bridge.signatureCreateFromPngBytes(bytes, name, kind);
      if (result.status === "error") {
        set({ error: saveErrorText(result.error) });
        return null;
      }
      set((state) => ({ items: withStored(state.items, result.data) }));
      return result.data;
    },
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
  }));
}

export const useSignatureStore = createSignatureStore({
  signatureList: () => commands.signatureList(),
  signatureImport: (path, kind) => commands.signatureImport(path, kind),
  signatureCreateFromPngBytes: (bytes, name, kind) =>
    commands.signatureCreateFromPngBytes(bytes, name, kind),
  signatureRename: (id, name) => commands.signatureRename(id, name),
  signatureDelete: (id) => commands.signatureDelete(id),
});
