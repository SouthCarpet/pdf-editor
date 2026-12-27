// Plan 177 A5 part F: the list of "Save to send". It turns the report of the
// finished copy into lines with a word for each kind of item.
import type { FlattenReport, ItemKind, NoteText } from "@/bindings";

export interface ListLine {
  labelKey: string;
  count: number;
  /** The texts of the notes, or the names of the fields. */
  notes?: NoteText[];
  names?: string[];
}

export interface ListPart {
  labelKey: string;
  lines: ListLine[];
}

const KINDS: Record<ItemKind, { labelKey: string }> = {
  text_box: { labelKey: "send.kind.text_box" },
  highlight: { labelKey: "send.kind.highlight" },
  underline: { labelKey: "send.kind.underline" },
  strike_out: { labelKey: "send.kind.strike_out" },
  squiggly: { labelKey: "send.kind.squiggly" },
  drawing: { labelKey: "send.kind.drawing" },
  line: { labelKey: "send.kind.line" },
  rectangle: { labelKey: "send.kind.rectangle" },
  ellipse: { labelKey: "send.kind.ellipse" },
  polygon: { labelKey: "send.kind.polygon" },
  polyline: { labelKey: "send.kind.polyline" },
  stamp: { labelKey: "send.kind.stamp" },
  note: { labelKey: "send.kind.note" },
  caret: { labelKey: "send.kind.caret" },
  attached_file: { labelKey: "send.kind.attached_file" },
  redaction_mark: { labelKey: "send.kind.redaction_mark" },
  other: { labelKey: "send.kind.other" },
};

/** The parts of the list that have a line. What the user must look at and
 * what is lost come first: the end of a long list is out of view. */
export function flatCopyList(report: FlattenReport): ListPart[] {
  const parts: ListPart[] = [
    { labelKey: "send.look_at", lines: warnings(report) },
    { labelKey: "send.lost", lines: lost(report) },
    { labelKey: "send.in_page", lines: inPage(report) },
    { labelKey: "send.stays", lines: stays(report) },
  ];
  return parts
    .map(({ labelKey, lines }) => ({ labelKey, lines: lines.filter(({ count }) => count > 0) }))
    .filter(({ lines }) => lines.length > 0);
}

/** True when the pages of the copy have something that was an item before. */
export function hasNewInPage(report: FlattenReport): boolean {
  return inPage(report).some(({ count }) => count > 0);
}

function countOf(report: FlattenReport, kind: ItemKind): number {
  return report.items.find((item) => item.kind === kind)?.count ?? 0;
}

function warnings(report: FlattenReport): ListLine[] {
  const { cut_fields, hidden_layers, prints_now } = report;
  return [
    { labelKey: "send.warning.cut_fields", count: cut_fields.length, names: cut_fields },
    { labelKey: "send.warning.hidden_layers", count: hidden_layers },
    { labelKey: "send.warning.redaction_marks", count: countOf(report, "redaction_mark") },
    { labelKey: "send.warning.prints_now", count: prints_now },
  ];
}

function inPage({ items, form_fields }: FlattenReport): ListLine[] {
  return [
    ...items.map(({ kind, count }) => ({ ...KINDS[kind], count })),
    { labelKey: "send.count.form_fields", count: form_fields },
  ];
}

function lost(report: FlattenReport): ListLine[] {
  return [
    { labelKey: "send.count.signatures", count: report.signatures },
    { labelKey: "send.count.note_texts", count: report.notes.length, notes: report.notes },
    { labelKey: "send.count.notes_left_out", count: report.notes_left_out },
    { labelKey: "send.count.hidden_items", count: report.hidden_items },
    { labelKey: "send.count.attached_files", count: report.attached_files },
    { labelKey: "send.count.empty_signature_fields", count: report.empty_signature_fields },
    { labelKey: "send.count.empty_items", count: report.empty_items },
  ];
}

function stays({ links, layers }: FlattenReport): ListLine[] {
  return [
    { labelKey: "send.count.links", count: links },
    { labelKey: "send.count.layers", count: layers },
  ];
}

/** The option to leave the notes out changes something in this document. */
export function hasNotes(report: FlattenReport): boolean {
  return countOf(report, "note") + report.notes_left_out > 0;
}
