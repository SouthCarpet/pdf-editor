// Plan 177 A6, fix round 1, F5: "A Pipeline with such a step stops before the
// first file with a sentence that names the step, in the way of the Stamp step.
// A saved preset of 1.1.0 opens."
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { startFlowCanvas } from "@/test/flowCanvas";

const fakes = vi.hoisted(() => ({
  listOcrBackends: vi.fn(async () => []),
  signatureList: vi.fn(async () => ({ status: "ok", data: [] })),
}));
vi.mock("@/bindings", () => ({ commands: fakes }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));

import { savedConfig } from "@/pipeline/savedSteps";
import { usePipelineStore } from "@/stores/pipelineStore";
import { PipelineEditor } from "../PipelineEditor";

const OPTIMIZE_OFF = {
  linearize: false,
  remove_unused: false,
  subset_fonts: false,
  object_streams: false,
  remove_metadata: [],
  flatten_annotations: false,
  // It only says how "Flatten annotations" works.
  flatten_include_forms: true,
  remove_form_data: false,
  ocr_language: null,
  convert_pdfa: null,
};

// The steps as a preset holds them, the sentence, and the step with something to do.
const STEPS = [
  [
    { kind: "optimize", options: OPTIMIZE_OFF },
    "The step Optimise has no option turned on. Select the step and choose at least one.",
    { kind: "optimize", options: { ...OPTIMIZE_OFF, linearize: true } },
  ],
  [
    { kind: "split", options: { ranges: [] } },
    "The step Split has no range of pages. Select the step and enter one, for example 1-3.",
    { kind: "split", options: { ranges: [{ from: 1, to: 2 }] } },
  ],
  [
    { kind: "extract", options: { pageInput: "" } },
    "The step Extract Pages has no pages that the app can read. Select the step and enter them, for example 1-3, 5.",
    { kind: "extract", options: { pageInput: "1" } },
  ],
  [
    { kind: "organize_rotate", rotations: [] },
    "The step Rotate has no pages to turn. Select the step and enter them, for example 1:90.",
    { kind: "organize_rotate", rotations: [[1, 90]] },
  ],
  [
    { kind: "organize_delete", pages: [] },
    "The step Delete pages has no pages to delete. Select the step and enter them, for example 1-3, 5.",
    { kind: "organize_delete", pages: [2] },
  ],
  [
    { kind: "organize_reorder", new_order: [] },
    "The step Reorder has no order. Select the step and enter the pages in their new order, for example 3, 1, 2.",
    { kind: "organize_reorder", new_order: [2, 1] },
  ],
] as const;

function openWith(saved: unknown) {
  render(<PipelineEditor />);
  const config = savedConfig(saved);
  const step = {
    id: "step",
    type: "pipeline_node",
    position: { x: 0, y: 0 },
    data: { kind: config.kind, config, label: config.kind },
  };
  act(() => {
    usePipelineStore.getState().loadGraph([step as never], []);
    usePipelineStore.getState().setSelected("step");
  });
}

const openRun = async () => {
  await userEvent.click(screen.getByRole("button", { name: "Run" }));
  return within(screen.getByRole("dialog", { name: "Run pipeline" }));
};

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  startFlowCanvas();
  usePipelineStore.getState().reset();
});

describe.each(STEPS)("a saved step $kind", (empty, sentence, filled) => {
  it("with nothing to do says what is missing and does not run", async () => {
    openWith(empty);
    const panel = within(screen.getByRole("region", { name: "Settings" }));
    expect(panel.getByText(sentence)).toBeVisible();

    const dialog = await openRun();
    expect(dialog.getByText(sentence)).toBeVisible();
    expect(dialog.getByRole("button", { name: "Run on files" })).toBeDisabled();
  });

  it("with something to do says nothing", async () => {
    openWith(filled);
    expect(screen.queryByText(sentence)).not.toBeInTheDocument();
    const dialog = await openRun();
    expect(dialog.getByRole("button", { name: "Run on files" })).toBeEnabled();
  });
});
