import { describe, expect, it } from "vitest";
import { DEFAULT_OPTIMIZE_OPTIONS } from "@/components/tools/options/defaults";
import { preservationFor } from "../preservation";

function optimize(flatten_annotations: boolean, flatten_include_forms: boolean) {
  return preservationFor({
    kind: "optimize",
    options: { ...DEFAULT_OPTIMIZE_OPTIONS, flatten_annotations, flatten_include_forms },
  });
}

// The Pipeline warns about a step that removes fields before a step that needs
// them. The same rule is in src-tauri/src/pipeline/preservation.rs.
describe("form fields in a flatten step of the Pipeline", () => {
  it("stay when only the notes and stamps go into the page", () => {
    expect(optimize(true, false).preserves.has("form_fields")).toBe(true);
  });

  it("can go when the fields go into the page as well", () => {
    expect(optimize(true, true).may_strip.has("form_fields")).toBe(true);
  });

  it("stay when nothing goes into the page", () => {
    expect(optimize(false, true).preserves.has("form_fields")).toBe(true);
  });
});
