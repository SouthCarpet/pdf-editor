// Joins the open form with the pages on screen: which boxes a click can select,
// and what a click does.
import { useCallback, useMemo } from "react";
import type { PageViewport } from "pdfjs-dist";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import { NO_FIELDS, useOpenForm } from "@/stores/openFormStore";
import { fieldAt, fieldsOnPage, type ScreenField } from "./formFieldBoxes";
import { replacedFieldIds } from "./savedOwnFields";

const NO_BOXES: ScreenField[] = [];

interface Args {
  docPath: string;
  pendingAnnotations: readonly ClientAnnotation[];
  /** The page with the focus, and its viewport when it is measured. */
  page: number;
  viewport: PageViewport | null;
  /** An own field, a value or a picture that waits for a save is selected. */
  hasPendingSelection: boolean;
  onSelect: () => void;
}

export function useFormFieldsOnPages({
  docPath,
  pendingAnnotations,
  page,
  viewport,
  hasPendingSelection,
  onSelect,
}: Args) {
  const openFields = useOpenForm((form) => (form.docPath === docPath ? form.fields : NO_FIELDS));
  const selection = useOpenForm((form) => (form.docPath === docPath ? form.selection : null));
  // A field whose new place waits for a save has a box of its own on the page.
  const fields = useMemo(() => {
    const replaced = replacedFieldIds(pendingAnnotations);
    return replaced.size === 0 ? openFields : openFields.filter((field) => !replaced.has(field.id));
  }, [openFields, pendingAnnotations]);
  const fieldsHere = useMemo(
    () => (viewport === null ? NO_BOXES : fieldsOnPage(fields, page, viewport)),
    [fields, page, viewport],
  );
  const selectField = useCallback(
    (fieldId: string) => {
      onSelect();
      useOpenForm.getState().select(fieldId, "page");
    },
    [onSelect],
  );
  /** A click on the other page of the pair in Book view. */
  const selectFieldAt = useCallback(
    (otherPage: number, otherViewport: PageViewport, x: number, y: number) => {
      const fieldId = fieldAt(fieldsOnPage(fields, otherPage, otherViewport), x, y);
      if (fieldId !== null) selectField(fieldId);
    },
    [fields, selectField],
  );
  return {
    fieldsHere,
    markedField: hasPendingSelection ? null : selection,
    selectField,
    selectFieldAt,
  };
}
