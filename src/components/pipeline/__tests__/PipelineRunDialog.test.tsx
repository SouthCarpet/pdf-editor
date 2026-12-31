// Plan 177 A1, fix round 2, finding 3: the Pipeline run dialog shows the
// cause of a failed read or save in the user's language.
//
// Rust sends the error of a run as two fields, a key and a detail, in two
// places: the error event of the progress channel, and one row of the report
// for each input that failed. Each test gives the dialog one of the two and
// expects the exact text of a locked file, in English and in Slovak. Before
// the fix the row held one formatted text ("io_error: file_locked"), which
// the dialog showed as it was.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import type { PipelineProgressEvent, PipelineRunReport } from "@/bindings";
import { nodeKindByKey } from "@/pipeline/nodeKinds";
import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";

const INPUT = "A:\\in\\report.pdf";
const FOLDER = "A:\\in";

const fakes = vi.hoisted(() => ({
  pipelineRunCmd: vi.fn(),
  pipelineRunOnFolderCmd: vi.fn(),
  cancelJob: vi.fn(),
  open: vi.fn(),
}));

vi.mock("@/bindings", () => ({ commands: fakes }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: fakes.open }));
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (event: PipelineProgressEvent) => void = () => {};
  },
}));

import { PipelineRunDialog } from "../PipelineRunDialog";

type Channel = { onmessage: (event: PipelineProgressEvent) => void };

const TEXT = {
  "en-GB": {
    runOnFiles: "Run on files",
    runOnFolder: "Run on folder",
    summary: "Done 1, failed 2. Wrote 3 files.",
    locked: "The file is open in another program. Close it there, then try again.",
  },
  sk: {
    runOnFiles: "Spustiť na súboroch",
    runOnFolder: "Spustiť na priečinku",
    summary: "Hotovo 1, zlyhalo 2. 3 zapísané súbory.",
    locked: "Súbor je otvorený v inom programe. Zatvorte ho tam a skúste to znova.",
  },
};

const LOCKED = { key: "io_error", data: { detail: "file_locked" } };

/** A report of a run in which `input` failed with a locked file. */
function lockedReport(input: string): { status: "ok"; data: PipelineRunReport } {
  return {
    status: "ok",
    data: {
      output_paths: [],
      files_written: 0, signed_inputs: 0,
      success: 0,
      failed: 1,
      errors: [{ input, error: LOCKED }],
      warnings: [],
    },
  };
}

function saveNode(): PipelineEditorNode {
  const meta = nodeKindByKey("save");
  return {
    id: "save-1",
    position: { x: 0, y: 0 },
    data: { kind: "save", config: meta.defaultPayload(), label: meta.label },
  } as unknown as PipelineEditorNode;
}

describe.each(["en-GB", "sk"] as const)("Pipeline run dialog, a locked file (%s)", (language) => {
  const text = TEXT[language];

  beforeEach(async () => {
    await i18n.changeLanguage(language);
    vi.clearAllMocks();
    usePipelineStore.setState({ nodes: [saveNode()], edges: [] });
  });

  it("shows the cause of the error event", async () => {
    fakes.open.mockResolvedValue([INPUT]);
    fakes.pipelineRunCmd.mockImplementation(async (_args: unknown, channel: Channel) => {
      channel.onmessage({ type: "error", job_id: "job", error: LOCKED });
      return { status: "ok", data: { output_paths: [], files_written: 0, signed_inputs: 0, success: 0, failed: 1, errors: [], warnings: [] } };
    });
    const user = userEvent.setup();
    render(<PipelineRunDialog open onClose={() => {}} />);

    await user.click(screen.getByRole("button", { name: text.runOnFiles }));

    expect(await screen.findByText(text.locked)).toHaveClass("k-alert-body");
  });

  // Oracle: plan 177 A6, controller call 2, "the run says how many files it
  // wrote, and that number is counted on the disk". The list has one path only.
  it("says the number of written files of the report, not the length of its list", async () => {
    fakes.open.mockResolvedValue([INPUT]);
    fakes.pipelineRunCmd.mockResolvedValue({
      status: "ok",
      data: { output_paths: [INPUT], files_written: 3, signed_inputs: 0, success: 1, failed: 2, errors: [], warnings: [] },
    });
    const user = userEvent.setup();
    render(<PipelineRunDialog open onClose={() => {}} />);

    await user.click(screen.getByRole("button", { name: text.runOnFiles }));

    expect(await screen.findByText(text.summary)).toBeInTheDocument();
  });

  it("shows the cause in the row of the file that failed", async () => {
    fakes.open.mockResolvedValue([INPUT]);
    fakes.pipelineRunCmd.mockResolvedValue(lockedReport(INPUT));
    const user = userEvent.setup();
    render(<PipelineRunDialog open onClose={() => {}} />);

    await user.click(screen.getByRole("button", { name: text.runOnFiles }));

    const row = (await screen.findByText(INPUT)).closest("tr")!;
    expect(within(row).getByText(text.locked)).toBeInTheDocument();
  });

  it("shows the cause in the row of a file of a folder run", async () => {
    fakes.open.mockResolvedValue(FOLDER);
    fakes.pipelineRunOnFolderCmd.mockResolvedValue(lockedReport(INPUT));
    const user = userEvent.setup();
    render(<PipelineRunDialog open onClose={() => {}} />);

    await user.click(screen.getByRole("button", { name: text.runOnFolder }));

    const row = (await screen.findByText(INPUT)).closest("tr")!;
    expect(within(row).getByText(text.locked)).toBeInTheDocument();
  });

  it("shows the cause when the run command itself fails", async () => {
    fakes.open.mockResolvedValue([INPUT]);
    fakes.pipelineRunCmd.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    const user = userEvent.setup();
    render(<PipelineRunDialog open onClose={() => {}} />);

    await user.click(screen.getByRole("button", { name: text.runOnFiles }));

    expect(await screen.findByText(text.locked)).toHaveClass("k-alert-body");
  });
});

// Plan 177 A3, part P1b: Rust sends a code with its values, and the dialog
// writes the sentence when it draws, in the language of that moment.
describe("Pipeline run dialog, the progress sentence", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    vi.clearAllMocks();
    usePipelineStore.setState({ nodes: [saveNode()], edges: [] });
  });

  it.each([
    [
      "a step of the run",
      { type: "progress", job_id: "job", ratio: 0, label: { code: "pipeline_node", step: 1, steps: 2, kind: "save" } },
      "Krok 1 z 2: Uložiť",
      "Step 1 of 2: Save",
    ],
    [
      "the end of a run over a folder",
      { type: "done", job_id: "job", message: { code: "finished", succeeded: 2, failed: 1 } },
      "Hotovo 2, zlyhalo 1",
      "Done 2, failed 1",
    ],
    [
      "a file of the run, whose name stays in every language",
      { type: "progress", job_id: "job", ratio: 0, label: { code: "file", step: 1, steps: 2, name: "Done.pdf" } },
      "[1/2] Done.pdf",
      "[1/2] Done.pdf",
    ],
  ] as const)("writes %s and follows a change of the language", async (_case, event, sk, en) => {
    fakes.open.mockResolvedValue([INPUT]);
    fakes.pipelineRunCmd.mockImplementation(async (_args: unknown, channel: Channel) => {
      channel.onmessage(event);
      return { status: "ok", data: { output_paths: [], files_written: 0, signed_inputs: 0, success: 1, failed: 0, errors: [], warnings: [] } };
    });
    const user = userEvent.setup();
    render(<PipelineRunDialog open onClose={() => {}} />);

    await user.click(screen.getByRole("button", { name: TEXT.sk.runOnFiles }));
    expect(await screen.findByText(sk)).toBeInTheDocument();
    await act(() => i18n.changeLanguage("en-GB"));

    expect(screen.getByText(en)).toBeInTheDocument();
  });
});

// A low window has no room for all sentences. jsdom has no layout, so these
// tests look at which part scrolls and what stands outside it.
describe("Pipeline run dialog, a content higher than the window", () => {
  const step = (kind: "organize_reorder" | "organize_rotate" | "organize_delete" | "save"): PipelineEditorNode => {
    const meta = nodeKindByKey(kind);
    const data = { kind, config: meta.defaultPayload(), label: meta.label };
    return { id: kind, position: { x: 0, y: 0 }, data } as unknown as PipelineEditorNode;
  };
  const dialog = () => within(screen.getByRole("dialog", { name: "Run pipeline" }));
  const body = () => dialog().getByRole("region", { name: "Run pipeline" });

  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    vi.clearAllMocks();
  });

  it("scrolls the sentences, and the title and the buttons stay", () => {
    usePipelineStore.setState({ nodes: [step("organize_reorder"), step("organize_rotate"), step("organize_delete")], edges: [] });
    render(<PipelineRunDialog open onClose={() => {}} />);

    const stops = screen.getAllByText(/^The step/);
    expect(stops).toHaveLength(3);
    for (const stop of stops) expect(body()).toContainElement(stop);
    expect(body()).toHaveClass("overflow-y-auto", "min-h-0");
    expect(body()).not.toContainElement(dialog().getByRole("heading", { name: "Run pipeline" }));
    for (const name of ["Run on files", "Run on folder"]) {
      expect(body()).not.toContainElement(dialog().getByRole("button", { name }));
    }
  });

  it("gives the keyboard the sentences when no button works", () => {
    usePipelineStore.setState({ nodes: [step("organize_delete")], edges: [] });
    render(<PipelineRunDialog open onClose={() => {}} />);

    expect(body()).toHaveFocus();
  });

  it("gives the keyboard the first button when the flow can run", () => {
    usePipelineStore.setState({ nodes: [step("save")], edges: [] });
    render(<PipelineRunDialog open onClose={() => {}} />);

    expect(dialog().getByRole("button", { name: "Run on files" })).toHaveFocus();
  });

  it("scrolls the table and an error in the same part, and no part inside it", async () => {
    usePipelineStore.setState({ nodes: [step("save")], edges: [] });
    fakes.open.mockResolvedValue([INPUT]);
    fakes.pipelineRunCmd.mockImplementation(async (_args: unknown, channel: Channel) => {
      channel.onmessage({ type: "error", job_id: "job", error: LOCKED });
      return lockedReport(INPUT);
    });
    const user = userEvent.setup();
    render(<PipelineRunDialog open onClose={() => {}} />);

    await user.click(screen.getByRole("button", { name: "Run on files" }));

    const row = await screen.findByText(INPUT);
    expect(body()).toContainElement(row);
    for (const text of screen.getAllByText(TEXT["en-GB"].locked)) expect(body()).toContainElement(text);
    expect(body().querySelector('[class*="overflow-y-auto"]')).toBeNull();
  });
});
