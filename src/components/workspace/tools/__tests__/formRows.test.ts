// The rows of the Forms panel. Oracle: plan 177 A6, call 20 ("the list of the
// fields is there once") and the order of the file.
import { describe, expect, it } from "vitest";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import { formField } from "@/test/formField";
import { formRows } from "../formRows";

function ownField(id: string, page: number, about: Partial<ClientAnnotation> = {}): ClientAnnotation {
  return {
    type: "form_field", page, rect: [0, 0, 20, 20], name: id, kind: "text",
    multiline: false, font_size: 0, __clientId: id, ...about,
  } as ClientAnnotation;
}
const ids = (...args: Parameters<typeof formRows>) => formRows(...args).map((row) => row.id);

describe("formRows", () => {
  it("puts a new field after the fields of its page", () => {
    const fields = [formField({ id: "1:0" }), formField({ id: "2:0", page_index: 1 })];
    expect(ids(fields, [ownField("new", 0)])).toEqual(["1:0", "new", "2:0"]);
  });

  it("keeps the order of the file for the fields of one page", () => {
    const fields = ["9:0", "3:0", "5:0"].map((id) => formField({ id }));
    expect(ids(fields, [])).toEqual(["9:0", "3:0", "5:0"]);
  });

  it("joins a new place with its field by the number in the file, not by the name", () => {
    const fields = [formField({ id: "1:0", name: "A" }), formField({ id: "2:0", name: "A" })];
    const moved = ownField("moved", 0, { __replaces: { object: 2, generation: 0 } });
    const rows = formRows(fields, [moved]);
    expect(rows.map((row) => row.pending?.__clientId ?? null)).toEqual([null, "moved"]);
  });

  it("says which field the next save removes, and forgets a new field that is gone", () => {
    const gone = ownField("gone", 0, { __deleted: true, __replaces: { object: 1, generation: 0 } });
    const rows = formRows([formField({ id: "1:0" })], [gone, ownField("never", 0, { __deleted: true })]);
    expect(rows).toMatchObject([{ id: "1:0", isDeleted: true, pending: null }]);
  });

  it("does not mix a note with the number of a field into the list", () => {
    const note = { type: "note", page: 0, __clientId: "n", __replaces: { object: 1, generation: 0 } };
    const rows = formRows([formField({ id: "1:0" })], [note as unknown as ClientAnnotation]);
    expect(rows).toMatchObject([{ id: "1:0", isDeleted: false, pending: null }]);
  });
});
