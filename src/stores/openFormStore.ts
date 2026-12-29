// The form of the document on screen, while the Forms tool is open: its fields
// and the one field that is selected. The list in the panel and the page read
// the same entry, so a row and a box are one field by its id. Two fields can
// have one name, and one field can have boxes on two pages.
import { create } from "zustand";
import type { FormField } from "@/bindings";

export const NO_FIELDS: FormField[] = [];

/** Who asked: a click on the page scrolls the list, a click in the list shows
 * the page, and the focus in a row only marks the field. */
export type SelectedBy = "page" | "list" | "focus";

export interface FieldSelection {
  fieldId: string;
  by: SelectedBy;
  /** Another number for each request, also for the same field. */
  serial: number;
}

interface OpenFormStore {
  docPath: string | null;
  fields: FormField[];
  selection: FieldSelection | null;
  showFields: (docPath: string, fields: FormField[]) => void;
  /** The Forms tool is closed: no page shows a field that a click selects. */
  close: () => void;
  select: (fieldId: string, by: SelectedBy) => void;
  deselect: () => void;
}

export const useOpenForm = create<OpenFormStore>((set) => ({
  docPath: null,
  fields: NO_FIELDS,
  selection: null,
  showFields: (docPath, fields) =>
    set((form) => ({
      docPath,
      fields,
      selection: form.docPath === docPath ? form.selection : null,
    })),
  close: () => set({ docPath: null, fields: NO_FIELDS, selection: null }),
  select: (fieldId, by) =>
    set(({ selection }) => {
      if (by === "focus" && selection?.fieldId === fieldId) return {};
      return { selection: { fieldId, by, serial: (selection?.serial ?? 0) + 1 } };
    }),
  deselect: () => set({ selection: null }),
}));
