// Plan 177 A6, part P, controller call 27: the user types and reads the numbers
// of pages from 1 in each step, and a preset of 1.1.0 keeps its pages. The
// file `pages-1.1.0.json` has the steps as the editor of 1.1.0 saved them. The
// Rust test `a_preset_of_1_1_0_keeps_its_pages` runs what `sent` holds.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";

vi.mock("@/bindings", () => ({ commands: { listOcrBackends: vi.fn(async () => []) } }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

import type { NodeKind } from "@/bindings";
import { nodeKindByKey, payloadToRust, type NodeKindKey, type NodeKindPayload } from "@/pipeline/nodeKinds";
import { savedConfig } from "@/pipeline/savedSteps";
import presets from "@/pipeline/__tests__/pages-1.1.0.json";
import { usePipelineStore } from "@/stores/pipelineStore";
import { NodeConfigPanel } from "../NodeConfigPanel";

const sent = () => payloadToRust(usePipelineStore.getState().nodes[0].data.config);

function openStep(config: NodeKindPayload) {
  const data = { kind: config.kind, config, label: config.kind };
  const node = { id: "step", type: "pipeline_node", position: { x: 0, y: 0 }, data };
  usePipelineStore.setState({ nodes: [node], edges: [] });
  function Panel() {
    return <NodeConfigPanel node={usePipelineStore((s) => s.nodes[0])} onRemoved={() => {}} />;
  }
  return render(<Panel />);
}

async function type(name: string, text: string) {
  const field = screen.getByLabelText(name);
  await userEvent.clear(field);
  await userEvent.type(field, text);
}

const choose = (name: string, option: string) =>
  userEvent.selectOptions(screen.getByLabelText(name), option);

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
});

interface PageStep {
  /** The user asks for page 2. */
  ask: () => Promise<void>;
  sends: Partial<Record<string, unknown>>;
}

/** Each kind of step. A new one needs an entry: null when it has no number of
 * a page, else what the user does and what the run gets. */
const STEPS: Record<NodeKindKey, PageStep | null> = {
  open_file: null,
  merge: null,
  convert_import: null,
  compress: null,
  optimize: null,
  unlock: null,
  ocr: null,
  stamp: null,
  watermark: null,
  save: null,
  convert: {
    ask: async () => {
      await choose("Pages", "Selected pages");
      await type("Page numbers", "2");
    },
    sends: { options: expect.objectContaining({ pages: { list: [2] } }) },
  },
  split: {
    ask: async () => {
      await type("Range 1 start page", "2");
      await type("Range 1 end page", "2");
    },
    sends: { ranges: [[2, 2]] },
  },
  extract: { ask: () => type("Page numbers", "2"), sends: { pages: [2] } },
  // The value of Crop and of Insert blank counts from 0.
  crop: {
    ask: () => type("Sample page for automatic detection", "2"),
    sends: { options: expect.objectContaining({ page_index: 1 }) },
  },
  organize_rotate: { ask: () => type("Pages and turns", "2:90"), sends: { rotations: [[2, 90]] } },
  organize_delete: { ask: () => type("Pages to delete", "2"), sends: { pages: [2] } },
  organize_reorder: { ask: () => type("New order of the pages", "2"), sends: { new_order: [2] } },
  organize_insert_blank: { ask: () => type("After page", "2"), sends: { after_page_index: 1 } },
};
const PAGE_STEPS = Object.entries(STEPS).flatMap(([kind, step]) =>
  step === null ? [] : [[kind as NodeKindKey, step] as const],
);

describe("page_numbers_start_from_1_in_each_step", () => {
  it.each(PAGE_STEPS)("%s: page 2 of the user is the second page", async (kind, step) => {
    openStep(nodeKindByKey(kind).defaultPayload());

    await step.ask();

    expect(sent()).toMatchObject(step.sends);
  });

  it.each(["en-GB", "sk"])("no step names a page 0 (%s)", async (language) => {
    await i18n.changeLanguage(language);
    for (const [kind] of PAGE_STEPS) {
      const { container } = openStep(nodeKindByKey(kind).defaultPayload());
      expect(container).not.toHaveTextContent(/0 =|from 0|od 0|1-based/);
      cleanup();
    }
  });
});

describe("a preset of 1.1.0 with pages", () => {
  it.each(presets)("$name shows its pages from 1 and sends the same", ({ config, sent: old, shown }) => {
    openStep(savedConfig(config));

    for (const [name, text] of Object.entries(shown)) {
      expect(screen.getByLabelText<HTMLInputElement>(name).value).toBe(text);
    }
    expect(sent()).toEqual(old);
  });
});

describe("the pages of the Crop step", () => {
  it("stay when the user changes how the box is found", async () => {
    openStep(nodeKindByKey("crop").defaultPayload());
    await choose("Apply to", "Odd pages");

    await userEvent.click(screen.getByLabelText("Detect the crop box automatically"));

    expect(screen.getByLabelText("Apply to")).toHaveDisplayValue("Odd pages");
    expect(sent()).toMatchObject({ options: { pages: "odd", auto_detect: false } });
  });
});

describe("a list of pages while the user types", () => {
  const cases: [NodeKindKey, string, string, Partial<NodeKind>][] = [
    ["organize_delete", "Pages to delete", "1, 3-4", { pages: [1, 3, 4] }],
    ["organize_reorder", "New order of the pages", "3, 1, 2", { new_order: [3, 1, 2] }],
    ["organize_rotate", "Pages and turns", "1:90, 3:180", { rotations: [[1, 90], [3, 180]] }],
    ["crop", "Crop box: x, y, width, height (PDF points)", "36, 36, 540, 720", {}],
  ];

  it.each(cases)("%s keeps each letter", async (kind, name, text, expected) => {
    openStep(nodeKindByKey(kind).defaultPayload());
    if (kind === "crop") {
      await userEvent.click(screen.getByLabelText("Detect the crop box automatically"));
    }

    await type(name, text);

    expect(screen.getByLabelText(name)).toHaveValue(text);
    expect(sent()).toMatchObject(kind === "crop" ? { options: { bbox: [36, 36, 540, 720] } } : expected);
  });

  // No document has page 0, so the run stops with a message.
  it("a wrong list says what is wrong and does not run as another list", async () => {
    openStep(nodeKindByKey("organize_delete").defaultPayload());

    await type("Pages to delete", "2, x");

    expect(screen.getByLabelText("Pages to delete")).toHaveAccessibleDescription(
      "Write numbers and ranges, for example 1-3, 5.",
    );
    expect(sent()).toEqual({ type: "organize_delete", pages: [0] });
  });

  it("page 0 is no page to put a blank page after", async () => {
    openStep(nodeKindByKey("organize_insert_blank").defaultPayload());

    await type("After page", "0");

    expect(screen.getByLabelText("After page")).toBeInvalid();
    expect(sent()).toMatchObject({ after_page_index: 0 });
  });
});
