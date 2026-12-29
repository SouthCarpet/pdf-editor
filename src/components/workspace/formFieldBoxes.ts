// Where the pages on screen show the fields of the form.
import type { PageViewport } from "pdfjs-dist";
import type { FormField } from "@/bindings";
import { toScreenRect, type ScreenRect } from "./detectedFieldGeometry";

export interface ScreenField {
  fieldId: string;
  box: ScreenRect;
}

/** Each box of each field on `page`, in the order of the list. */
export function fieldsOnPage(
  fields: readonly FormField[],
  page: number,
  viewport: PageViewport,
): ScreenField[] {
  return fields.flatMap((field) =>
    field.boxes.flatMap(({ page_index, rect }) => {
      const box = page_index === page ? toScreenRect(rect, viewport) : null;
      return box === null ? [] : [{ fieldId: field.id, box }];
    }),
  );
}

/** The field under a point of the page. The last one is on top. */
export function fieldAt(fields: readonly ScreenField[], x: number, y: number): string | null {
  const hit = fields.filter(
    ({ box }) => x >= box.x && x <= box.x + box.width && y >= box.y && y <= box.y + box.height,
  );
  return hit.at(-1)?.fieldId ?? null;
}

/** The pages with a box of the field, each once. */
export function pagesOfField(field: FormField): number[] {
  const pages = field.boxes.flatMap(({ page_index }) => (page_index === null ? [] : [page_index]));
  return [...new Set(pages)];
}
