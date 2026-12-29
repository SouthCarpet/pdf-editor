// The list of the Forms panel: each field once. A field of the user has one row
// from the moment it is on the page: first it waits for a save, then it is in
// the file and has a value, and a new place waits in the same row.
import type { FormField } from "@/bindings";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import type { OwnFieldAnnotation } from "../pendingAnnotationGeometry";

export type PendingOwnField = ClientAnnotation & OwnFieldAnnotation;

export interface FormRow {
  /** The id of the field in the file, or of the item that waits for a save. */
  id: string;
  /** The field in the file. Null for a field that no save wrote. */
  field: FormField | null;
  /** The new field, or the new place of `field`. */
  pending: PendingOwnField | null;
  /** The next save takes the field out of the file. */
  isDeleted: boolean;
}

export function formRows(
  fields: readonly FormField[],
  items: readonly ClientAnnotation[],
): FormRow[] {
  const waiting = new Map<string, PendingOwnField>();
  for (const item of items) {
    if (item.type === "form_field") waiting.set(fieldIdOf(item), item);
  }
  const rows = fields.map((field): FormRow => {
    const item = waiting.get(field.id) ?? null;
    waiting.delete(field.id);
    const isDeleted = item?.__deleted === true;
    return { id: field.id, field, pending: isDeleted ? null : item, isDeleted };
  });
  for (const [id, item] of waiting) {
    if (!item.__deleted) rows.push({ id, field: null, pending: item, isDeleted: false });
  }
  return rows.sort((left, right) => pageOf(left) - pageOf(right));
}

function fieldIdOf(item: PendingOwnField): string {
  const { __replaces: old } = item;
  return old === undefined ? item.__clientId : `${old.object}:${old.generation}`;
}

/** A field that no page shows comes first, as in the list of the file. */
function pageOf({ field, pending }: FormRow): number {
  return pending?.page ?? field?.page_index ?? -1;
}
