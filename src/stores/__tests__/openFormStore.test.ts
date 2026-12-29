// The one selected field of the open form. Oracle: plan 177 A6, call 20.
import { beforeEach, describe, expect, it } from "vitest";
import { formField } from "@/test/formField";
import { useOpenForm } from "../openFormStore";

const form = () => useOpenForm.getState();

describe("the selected field", () => {
  beforeEach(() => {
    form().close();
    form().showFields("A:/one.pdf", [formField()]);
  });

  it("a second click on the same field is a new request", () => {
    form().select("10:0", "page");
    const first = form().selection!.serial;
    form().select("10:0", "page");
    expect(form().selection!.serial).toBeGreaterThan(first);
  });

  it("the focus that follows a click does not replace the request of the click", () => {
    form().select("10:0", "page");
    form().select("10:0", "focus");
    expect(form().selection).toMatchObject({ fieldId: "10:0", by: "page" });
  });

  it("stays when a save reads the same file again, and goes with another file", () => {
    form().select("10:0", "list");
    form().showFields("A:/one.pdf", [formField({ value: "x" })]);
    expect(form().selection?.fieldId).toBe("10:0");
    form().showFields("A:/two.pdf", [formField()]);
    expect(form().selection).toBeNull();
  });

  it("closing the tool leaves no field on the page", () => {
    form().select("10:0", "list");
    form().close();
    expect(form()).toMatchObject({ docPath: null, fields: [], selection: null });
  });
});
