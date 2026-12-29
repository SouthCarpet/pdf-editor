// Plan 177 A6 part O, controller call 20: each field is in the list once, a
// value with lines keeps its lines, and a signature field shows words. The
// panel reads the fields from a fake of the Rust command; the bytes of the file
// are the subject of `services/forms_tests.rs`.
import { useState } from "react";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import type { FormField, OwnFieldKind, SignatureState } from "@/bindings";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useAnnotations, type NewAnnotation } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useFormDrafts } from "@/stores/formDraftStore";
import { historyStore } from "@/stores/historyStore";
import { formField } from "@/test/formField";

const mocks = vi.hoisted(() => ({
  readFormFieldsCmd: vi.fn(),
  setFormValuesCmd: vi.fn(),
  autosavePut: vi.fn(),
  signatureState: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: mocks }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

import { resetFakeBridge } from "@/test/fakeTauriBridge";
import { EditFormsPanel } from "../EditFormsPanel";

const DOC = "A:/tmp/177/fields.pdf";
const NEW_FIELD: NewAnnotation = {
  type: "form_field", page: 0, rect: [100, 650, 240, 672],
  name: "Employee", kind: "text", multiline: false, font_size: 12,
};

function Panel() {
  const [placement, setPlacement] = useState<OwnFieldKind | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  return (
    <>
      <output>{placement ?? "none"}</output>
      <DropdownMenu>
        <DropdownMenuTrigger>More tools</DropdownMenuTrigger>
        <DropdownMenuContent>
          <DropdownMenuItem>Print</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <EditFormsPanel
        docPath={DOC}
        fieldPlacement={placement}
        onFieldPlacementChange={setPlacement}
        selectedOwnFieldId={selected}
        onSelectOwnField={setSelected}
      />
    </>
  );
}

async function openPanel(fields: FormField[]): Promise<void> {
  mocks.readFormFieldsCmd.mockResolvedValue({ status: "ok", data: fields });
  render(<Panel />);
  await screen.findByRole("heading", { name: "Own fields" });
}
const typed = (fieldId = "10:0") => useFormDrafts.getState().byDoc[DOC]?.values[fieldId];
const rows = () => screen.queryAllByRole("listitem");

beforeEach(async () => {
  vi.clearAllMocks();
  resetFakeBridge();
  mocks.autosavePut.mockResolvedValue({ status: "ok", data: null });
  mocks.signatureState.mockResolvedValue({ status: "ok", data: null });
  useAnnotations.setState({ byDoc: {} });
  historyStore.setState({ byDoc: {} });
  useFormDrafts.setState({ byDoc: {} });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
  await i18n.changeLanguage("en-GB");
});

describe("a value with lines", () => {
  it("shows its lines, and Enter makes a new one", async () => {
    await openPanel([formField({ multiline: true, value: "one\ntwo" })]);
    const box = screen.getByRole("textbox", { name: "Applicant" });
    expect(box).toHaveValue("one\ntwo");

    await userEvent.type(box, "{Enter}three");

    expect(typed()).toBe("one\ntwo\nthree");
  });

  it("keeps 200 lines", async () => {
    const lines = Array.from({ length: 200 }, (_, line) => `riadok č. ${line + 1}`).join("\n");
    await openPanel([formField({ multiline: true, value: lines })]);
    expect(screen.getByRole("textbox", { name: "Applicant" })).toHaveValue(lines);
  });

  it("a field of one line takes no line break, also not from a paste", async () => {
    await openPanel([formField({ value: "one\ntwo" })]);
    const box = screen.getByRole("textbox", { name: "Applicant" });
    expect(box).toHaveValue("one two");

    await userEvent.type(box, "{Enter}");
    await userEvent.paste("three\nfour");

    expect(typed()).not.toMatch(/[\r\n]/);
  });

  it("opening the panel changes no value", async () => {
    await openPanel([formField({ value: "one\ntwo" })]);
    expect(typed()).toBeUndefined();
    expect(screen.getByRole("button", { name: "Save filled copy" })).toBeDisabled();
  });
});

describe("a signature field", () => {
  const signed = formField({ name: "Podpis", kind: "signature", signature: "signed" });

  it("says that it is empty, and has no text box", async () => {
    await openPanel([formField({ ...signed, signature: "empty" })]);
    expect(within(rows()[0]).getByText("Empty, not signed")).toBeInTheDocument();
    expect(within(rows()[0]).queryByRole("textbox")).toBeNull();
    expect(mocks.signatureState).not.toHaveBeenCalled();
  });

  it.each([
    ["unchanged", "This file is signed, and nothing was changed after the last signature."],
    ["changed", "This file was changed after signing, and its signature no longer matches it."],
    ["cannot_check", "This file has a digital signature that PDF Editor cannot check."],
  ] as [SignatureState, string][])("gives the answer of the app: %s", async (state, sentence) => {
    mocks.signatureState.mockResolvedValue({ status: "ok", data: state });
    await openPanel([signed]);
    expect(await within(rows()[0]).findByText(sentence)).toBeInTheDocument();
    expect(within(rows()[0]).getByText("Signed")).toBeInTheDocument();
    expect(within(rows()[0]).queryByRole("textbox")).toBeNull();
    expect(rows()[0]).not.toHaveTextContent(/valid|trusted/i);
  });

  it("asks once about the file, also with many signed fields", async () => {
    mocks.signatureState.mockResolvedValue({ status: "ok", data: "unchanged" });
    await openPanel([signed, { ...signed, id: "11:0" }, { ...signed, id: "12:0" }]);
    expect(await screen.findAllByText(/nothing was changed after/)).toHaveLength(3);
    expect(mocks.signatureState).toHaveBeenCalledTimes(1);
  });

  it("a time stamp has its own name, not the one that a program made up", async () => {
    await openPanel([formField({ ...signed, name: "DocTimeStamp-7f3a", signature: "time_stamp" })]);
    expect(screen.getByRole("button", { name: "Time stamp Page 1" })).toBeInTheDocument();
    expect(screen.queryByText(/7f3a/)).toBeNull();
  });
});

describe("the list has each field once", () => {
  const own = formField({ id: "7:0", name: "Employee", value: "Anna", own: true });

  it("a saved own field has one row with its value and its layout", async () => {
    await openPanel([own]);
    expect(rows()).toHaveLength(1);
    const row = within(rows()[0]);
    expect(row.getByRole("textbox", { name: "Employee" })).toHaveValue("Anna");
    expect(row.getByText("text, own field")).toBeInTheDocument();

    await userEvent.click(row.getByRole("button", { name: "Edit layout: Employee" }));

    expect(rows()).toHaveLength(1);
    expect(row.getByText("text, own field, new place not saved yet")).toBeInTheDocument();
    expect(row.getByRole("textbox", { name: "Employee" })).toHaveValue("Anna");
    // The button is gone, and the keys go on in its row.
    expect(row.getByRole("button", { name: "Employee Page 1" })).toHaveFocus();
  });

  it("a new own field says that it is not saved yet", async () => {
    await openPanel([]);
    act(() => void useAnnotations.getState().add(DOC, NEW_FIELD));
    expect(rows()).toHaveLength(1);
    expect(within(rows()[0]).getByText("text, own field, not saved yet")).toBeInTheDocument();
  });

  it("a deleted own field says what the next save does", async () => {
    await openPanel([own, formField({ id: "8:0", name: "Date" })]);
    await userEvent.click(screen.getByRole("button", { name: "Edit layout: Employee" }));
    await userEvent.click(screen.getByRole("button", { name: "Delete field" }));

    const deleted = rows().find((row) => row.textContent?.includes("Employee"))!;
    expect(deleted).toHaveTextContent("The next save removes this field. Undo puts it back.");
    expect(within(deleted).queryByRole("textbox")).toBeNull();
    expect(screen.getByRole("button", { name: "Date Page 1" })).toHaveFocus();
  });

  it("fields with no name, with no page and that are read only have their words", async () => {
    await openPanel([
      formField({ id: "1:0", name: "", page_index: null }),
      formField({ id: "2:0", name: "Total", value: "7", read_only: true }),
    ]);
    expect(screen.getByRole("button", { name: "Unnamed field On no page" })).toBeInTheDocument();
    expect(screen.getByText("text, read-only")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Total" })).toBeDisabled();
  });

  it("500 fields: typing in one leaves the other rows as they are", async () => {
    const fields = Array.from({ length: 500 }, (_, at) => formField({ id: `${at + 1}:0`, name: `F${at}` }));
    await openPanel(fields);
    expect(rows()).toHaveLength(500);

    const box = document.getElementById("form-field-250:0") as HTMLInputElement;
    await userEvent.type(box, "x");

    expect(typed("250:0")).toBe("x");
    expect(screen.getByText("1 change")).toBeInTheDocument();
  });
});

// Oracle: one Escape closes one thing (plan 177 A4 part F).
describe("Escape while a field is being placed", () => {
  it("closes an open menu first and keeps the placement", async () => {
    await openPanel([]);
    await userEvent.click(screen.getByRole("button", { name: "Text field" }));
    act(() => screen.getByRole("button", { name: "More tools" }).focus());
    await userEvent.keyboard("{Enter}");
    expect(await screen.findByRole("menu")).toBeInTheDocument();

    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    expect(document.querySelector("output")).toHaveTextContent("text");

    await userEvent.keyboard("{Escape}");
    expect(document.querySelector("output")).toHaveTextContent("none");
  });

  it("the arrow keys of an open menu do not move the selected own field", async () => {
    await openPanel([]);
    act(() => void useAnnotations.getState().add(DOC, NEW_FIELD));
    await userEvent.click(screen.getByRole("button", { name: "Employee Page 1" }));
    act(() => screen.getByRole("button", { name: "More tools" }).focus());
    await userEvent.keyboard("{Enter}");
    await screen.findByRole("menu");

    await userEvent.keyboard("{ArrowDown}");

    expect(useAnnotations.getState().byDoc[DOC][0]).toMatchObject({ rect: [100, 650, 240, 672] });
  });
});
