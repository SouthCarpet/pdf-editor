// Plan 119 p1 regression: a filled value must stay visible in every tool
// and sub-tool, not only in the ones that can edit it.
import { describe, expect, it } from "vitest";
import type { EditSubTool, WorkspaceTool } from "@/stores/workspaceStore";
import { pageOverlayMode, type PageOverlayInput } from "../pageOverlayMode";

function input(overrides: Partial<PageOverlayInput>): PageOverlayInput {
  return {
    activeTool: "edit",
    editSubTool: "forms",
    hasDetectedFields: false,
    hasFormFields: false,
    hasPendingOnPage: false,
    placingStamp: false,
    ...overrides,
  };
}

const OTHER_TOOLS: WorkspaceTool[] = ["organize", "crop", "extract", "ocr", "compare"];
const EDITING_SUB_TOOLS: EditSubTool[] = ["forms", "annotations", "signature", "stamp"];

describe("pageOverlayMode", () => {
  it("previews pending values read-only in the Text sub-tool", () => {
    expect(pageOverlayMode(input({ editSubTool: "text", hasPendingOnPage: true }))).toBe(
      "preview",
    );
  });

  it.each(OTHER_TOOLS)("previews pending values read-only in the %s tool", (activeTool) => {
    expect(pageOverlayMode(input({ activeTool, hasPendingOnPage: true }))).toBe("preview");
  });

  it.each(EDITING_SUB_TOOLS)("edits pending values in the %s sub-tool", (editSubTool) => {
    expect(pageOverlayMode(input({ editSubTool, hasPendingOnPage: true }))).toBe("edit");
  });

  it("edits when Forms has detected fields and nothing is filled yet", () => {
    expect(pageOverlayMode(input({ hasDetectedFields: true }))).toBe("edit");
  });

  // A click on a field of the form needs a target on the page.
  it("edits in Forms when the page has a field of the form", () => {
    expect(pageOverlayMode(input({ hasFormFields: true }))).toBe("edit");
    expect(pageOverlayMode(input({ editSubTool: "annotations", hasFormFields: true }))).toBe("none");
  });

  it("does not show detected fields in the Annotations sub-tool", () => {
    expect(pageOverlayMode(input({ editSubTool: "annotations", hasDetectedFields: true }))).toBe(
      "none",
    );
  });

  it.each(["signature", "stamp"] as const)("edits while a %s is being placed", (editSubTool) => {
    expect(pageOverlayMode(input({ editSubTool, placingStamp: true }))).toBe("edit");
  });

  it.each(["signature", "stamp"] as const)("offers the found fields for a %s", (editSubTool) => {
    expect(pageOverlayMode(input({ editSubTool, hasDetectedFields: true }))).toBe("edit");
  });

  it("mounts nothing when the page has no pending value", () => {
    expect(pageOverlayMode(input({ editSubTool: "text", hasDetectedFields: true }))).toBe("none");
    expect(pageOverlayMode(input({ activeTool: "crop" }))).toBe("none");
  });
});
