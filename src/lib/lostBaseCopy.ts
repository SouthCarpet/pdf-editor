// Plan 177 A3 P4: "Save as" when the base copy of a document is gone or
// damaged. The saved file still holds everything from before the timed saves
// and what the last timed save wrote. The save starts from it and replaces
// each object that the timed save wrote, so the new file holds each item
// once, in its last form.
//
// An object number of the base copy never goes onto the saved file. An item
// that names one, and that the timed save did not write, stops the save.
import { commands, type AnnotationRef } from "@/bindings";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import { useDocuments, type DocId, type SaveSnapshot, type TimedWork } from "@/stores/documentStore";
import {
  NO_FORM_DRAFT,
  useFormDrafts,
  type FormPlace,
  type FormValues,
} from "@/stores/formDraftStore";
import { sameStamp, stampOf } from "@/lib/fileStamp";
import { typedFormValues } from "@/lib/formDraftSave";

/** The start of a save without the base copy, or null when it is not safe. */
export async function workOnSavedFile(
  docId: DocId,
  snapshot: SaveSnapshot,
): Promise<{ source: string; snapshot: SaveSnapshot } | null> {
  const { savedPath, savedStamp, timedSave } = useDocuments.getState().documents.get(docId) ?? {};
  if (!savedPath || !timedSave?.written) return null;
  if (!sameStamp(await stampOf(savedPath), savedStamp)) return null;
  const annotations = itemsOnSavedFile(snapshot.annotations, timedSave.written);
  if (annotations === null) return null;
  const formValues = snapshot.formValues ?? valuesToPutBack(docId, timedSave.written);
  if (formValues !== null && !(await hasSameFields(docId, savedPath, formValues))) return null;
  return { source: savedPath, snapshot: { annotations, formValues } };
}

/**
 * The items of `current` in the same order, each one in place of the object
 * that the timed save wrote for it, and then the removal of each object
 * whose item is gone. Null when an item names an object of the base copy
 * that the saved file does not have.
 */
function itemsOnSavedFile(
  current: readonly ClientAnnotation[],
  written: TimedWork,
): ClientAnnotation[] | null {
  const refs = new Map(
    written.annotations.map((item, index) => [item.__clientId, written.refs[index] ?? null]),
  );
  const ids = new Set(current.map((item) => item.__clientId));
  const gone = written.annotations.filter((item) => !ids.has(item.__clientId));
  const namesBaseCopy =
    current.some((item) => item.__replaces !== undefined && !refs.has(item.__clientId)) ||
    gone.some((item) => item.__replaces !== undefined);
  if (namesBaseCopy) return null;

  const kept = current.map((item) => inPlaceOf(item, refs.get(item.__clientId) ?? null));
  const removed = gone.flatMap((item) => {
    const ref = refs.get(item.__clientId) ?? null;
    return ref === null ? [] : [{ ...inPlaceOf(item, ref), __deleted: true }];
  });
  return [...kept, ...removed];
}

function inPlaceOf(item: ClientAnnotation, ref: AnnotationRef | null): ClientAnnotation {
  return { ...item, __replaces: ref ?? undefined };
}

/** The user took every typed value back after the timed save, and the saved
 * file still holds them. The draft keeps the value that each field had. */
function valuesToPutBack(docId: DocId, written: TimedWork): FormValues | null {
  return written.formValues === null ? null : typedFormValues(docId);
}

/** True when each typed value belongs to a field that has the same number,
 * kind and place in the saved file as it had in the base copy. */
async function hasSameFields(
  docId: DocId,
  savedPath: string,
  values: FormValues,
): Promise<boolean> {
  const read = await commands.readFormFieldsCmd(savedPath);
  if (read.status === "error") return false;
  const { places } = useFormDrafts.getState().byDoc[docId] ?? NO_FORM_DRAFT;
  const fields = new Map(read.data.map((field) => [field.id, field]));
  return Object.keys(values).every((id) => samePlace(fields.get(id), places[id]));
}

function samePlace(field: FormPlace | undefined, place: FormPlace | undefined): boolean {
  return (
    field !== undefined &&
    place !== undefined &&
    field.kind === place.kind &&
    field.page_index === place.page_index &&
    field.rect.every((side, index) => side === place.rect[index])
  );
}
