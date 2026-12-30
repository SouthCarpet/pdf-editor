// Plan 177 A6, part P, controller call 25: the Watermark step retires. The
// preset is the one that version 1.1.0 wrote; the expected texts are the call.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { startFlowCanvas } from "@/test/flowCanvas";

const fakes = vi.hoisted(() => ({
  pipelinePresetList: vi.fn(),
  pipelinePresetCreate: vi.fn(),
  pipelineRunCmd: vi.fn(),
  listOcrBackends: vi.fn(async () => ({ status: "ok", data: [] })),
  signatureList: vi.fn(async () => ({ status: "ok", data: [] })),
}));
vi.mock("@/bindings", () => ({ commands: fakes }));

import { usePipelineStore } from "@/stores/pipelineStore";
import { PipelineEditor } from "../PipelineEditor";

const WATERMARK = { kind: "watermark", text: "KÓPIA", opacity: 0.25 };
const PRESET = {
  nodes: [
    ["merge", { kind: "merge" }],
    ["mark", WATERMARK],
    ["save", { kind: "save", dir: "C:\\out", name_template: "{stem}.pdf" }],
  ].map(([id, config], index) => ({
    id: id as string,
    type: "pipeline_node",
    position: { x: 100, y: 100 * index },
    data: { kind: (config as { kind: string }).kind, config, label: "" },
  })),
  edges: [
    { id: "e1", source: "merge", target: "mark" },
    { id: "e2", source: "mark", target: "save" },
  ],
};
const NOTE =
  "The step Watermark does not run. Remove it, and add the step Stamp, which puts a saved stamp on the pages.";
const store = () => usePipelineStore.getState();

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  startFlowCanvas();
  store().reset();
  fakes.pipelineRunCmd.mockReset();
  fakes.pipelinePresetCreate.mockReset().mockResolvedValue({ status: "ok", data: 1 });
  fakes.pipelinePresetList.mockResolvedValue({
    status: "ok",
    data: [{ id: 1, name: "Old", description: null, graph_json: JSON.stringify(PRESET) }],
  });
});

async function openPreset() {
  const view = render(<PipelineEditor />);
  await userEvent.click(screen.getByRole("button", { name: "Load preset" }));
  const dialog = await screen.findByRole("dialog");
  await userEvent.click(await within(dialog).findByRole("button", { name: "Load preset" }));
  await waitFor(() => expect(store().nodes).toHaveLength(3));
  return view;
}

it("the list of steps does not offer Watermark", () => {
  render(<PipelineEditor />);

  const steps = screen.getByRole("region", { name: "Steps" });
  expect(within(steps).queryByRole("button", { name: "Watermark" })).not.toBeInTheDocument();
});

describe("a preset with a Watermark step", () => {
  it("a_preset_with_a_watermark_step_opens_and_does_not_run", async () => {
    await openPreset();
    await userEvent.click(screen.getByRole("button", { name: "Run" }));

    const dialog = screen.getByRole("dialog", { name: "Run pipeline" });
    expect(within(dialog).getByText(NOTE)).toBeVisible();
    expect(within(dialog).getByRole("button", { name: "Run on files" })).toBeDisabled();
    expect(within(dialog).getByRole("button", { name: "Run on folder" })).toBeDisabled();
  });

  it("the step says that it does not run and names Stamp", async () => {
    const { container } = await openPreset();
    act(() => container.querySelector<HTMLElement>('[data-id="mark"]')!.focus());
    await userEvent.keyboard("{Enter}");

    const panel = screen.getByRole("region", { name: "Settings" });
    expect(await within(panel).findByText(NOTE)).toBeVisible();
  });

  // Since controller call 37 the two steps beside it need a line.
  it("runs again after the user removes the step and connects the others", async () => {
    await openPreset();
    act(() => store().removeNode("mark"));
    expect(screen.getByRole("status")).toHaveTextContent("not connected: Merge and Save.");
    const line = { source: "merge", target: "save", sourceHandle: null, targetHandle: null };
    act(() => store().connect(line));
    await userEvent.click(screen.getByRole("button", { name: "Run" }));

    expect(screen.queryByText(NOTE)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Run on files" })).toBeEnabled();
  });

  it("keeps its text and its opacity when the user saves it again", async () => {
    await openPreset();
    await userEvent.click(screen.getByRole("button", { name: "Save preset" }));
    const dialog = screen.getByRole("dialog", { name: "Save preset" });
    await userEvent.type(within(dialog).getByLabelText("Preset name"), "Copy");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));

    await waitFor(() => expect(fakes.pipelinePresetCreate).toHaveBeenCalled());
    const [{ graph_json }] = fakes.pipelinePresetCreate.mock.lastCall!;
    expect(JSON.parse(graph_json).nodes[1].data.config).toEqual(WATERMARK);
  });

  it("a connection to the step has no warning", async () => {
    await openPreset();

    const panel = screen.getByRole("region", { name: "Settings" });
    expect(within(panel).queryByRole("list", { name: "Warnings" })).not.toBeInTheDocument();
  });
});
