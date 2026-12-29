// A form field as `read_form_fields` gives it: an empty text field of one line
// with one box on page 1. A test names only what it is about.
import type { FormField } from "@/bindings";

export const FIELD_RECT: FormField["rect"] = [100, 600, 240, 622];

export function formField(about: Partial<FormField> = {}): FormField {
  const { page_index = 0, rect = FIELD_RECT } = about;
  return {
    id: "10:0",
    name: "Applicant",
    kind: "text",
    value: null,
    page_index,
    rect,
    boxes: page_index === null ? [] : [{ page_index, rect }],
    options: [],
    multiline: false,
    signature: null,
    read_only: false,
    required: false,
    own: false,
    ...about,
  };
}
