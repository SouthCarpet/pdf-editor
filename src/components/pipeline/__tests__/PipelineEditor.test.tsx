// Plan 177 A6, part P, controller calls 22 and 23: the direction and the size
// of the graph. Oracle: the two calls and the table of states in the brief.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { startFlowCanvas } from "@/test/flowCanvas";

const fakes = vi.hoisted(() => ({
  pipelinePresetList: vi.fn(),
  pipelinePresetCreate: vi.fn(),
  listOcrBackends: vi.fn(async () => ({ status: "ok", data: [] })),
  signatureList: vi.fn(async () => ({ status: "ok", data: [] })),
}));
vi.mock("@/bindings", () => ({ commands: fakes }));

import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";
import { PipelineEditor } from "../PipelineEditor";

const store = () => usePipelineStore.getState();
const placeOf = (node: PipelineEditorNode) => node.position;

/** A preset of 1.1.0, from top to bottom, as that version wrote it. */
const PRESET_1_1_0 = {
  nodes: [
    ["open", "open_file", { kind: "open_file", paths: [] }, "Open file", 120, 80],
    [
      "compress",
      "compress",
      { kind: "compress", options: { preset: "high" } },
      "Compress",
      148,
      136,
    ],
    [
      "save",
      "save",
      { kind: "save", dir: "C:\\out", name_template: "{stem}.pdf" },
      "Save",
      100.5,
      400,
    ],
  ].map(([id, kind, config, label, x, y]) => ({
    id,
    type: "pipeline_node",
    position: { x, y },
    data: { kind, config, label },
  })),
  edges: [
    { id: "e1", source: "open", target: "compress" },
    { id: "e2", source: "compress", target: "save" },
  ],
};

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  startFlowCanvas();
  store().reset();
  fakes.pipelinePresetCreate.mockReset().mockResolvedValue({ status: "ok", data: 1 });
  fakes.pipelinePresetList.mockResolvedValue({
    status: "ok",
    data: [{ id: 1, name: "Old", description: null, graph_json: JSON.stringify(PRESET_1_1_0) }],
  });
});

const add = (step: string) => userEvent.click(screen.getByRole("button", { name: step }));

async function openPreset() {
  await userEvent.click(screen.getByRole("button", { name: "Load preset" }));
  const load = (await screen.findByText("Old")).closest("div.flex.items-start") as HTMLElement;
  await userEvent.click(within(load).getByRole("button", { name: "Load preset" }));
  await waitFor(() => expect(store().nodes).toHaveLength(3));
}

describe("a small flow", () => {
  it("runs from the first step on, and not while it is empty", async () => {
    render(<PipelineEditor />);
    const run = screen.getByRole("button", { name: "Run" });
    expect(run).toBeDisabled();

    await add("Compress");

    expect(run).toBeEnabled();
  });
});

describe("direction", () => {
  it("pipeline_edges_left_to_right", async () => {
    const { container } = render(<PipelineEditor />);
    await add("Merge");

    const node = container.querySelector(".react-flow__node")!;
    expect(node.querySelector(".react-flow__handle.target")).toHaveClass("react-flow__handle-left");
    expect(node.querySelector(".react-flow__handle.source")).toHaveClass(
      "react-flow__handle-right"
    );
  });

  it("the help text says how to connect two steps", () => {
    render(<PipelineEditor />);

    expect(
      screen.getByText(/drag from the dot on its right side to the dot on the left side/)
    ).toBeVisible();
  });
});

describe("a preset of 1.1.0", () => {
  const places = PRESET_1_1_0.nodes.map((node) => node.position);

  it("pipeline_preset_keeps_positions", async () => {
    render(<PipelineEditor />);
    await openPreset();

    expect(store().nodes.map(placeOf)).toEqual(places);
  });

  it("is saved with the same positions when the user moved nothing", async () => {
    render(<PipelineEditor />);
    await openPreset();
    await userEvent.click(screen.getByRole("button", { name: "Save preset" }));
    await userEvent.type(screen.getByLabelText("Preset name"), "Copy");
    const dialog = screen.getByRole("dialog", { name: "Save preset" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));

    await waitFor(() => expect(fakes.pipelinePresetCreate).toHaveBeenCalled());
    const [{ graph_json }] = fakes.pipelinePresetCreate.mock.lastCall!;
    const saved = JSON.parse(graph_json) as typeof PRESET_1_1_0;
    expect(saved.nodes.map((node) => node.position)).toEqual(places);
  });
});

describe("Arrange left to right", () => {
  it("moves the steps of an old preset only when the user asks", async () => {
    render(<PipelineEditor />);
    await openPreset();
    await userEvent.click(screen.getByRole("button", { name: "Arrange left to right" }));

    const [open, compress, save] = store().nodes.map(placeOf);
    expect([open.y, compress.y, save.y]).toEqual([0, 0, 0]);
    expect(open.x < compress.x && compress.x < save.x).toBe(true);
  });
});

describe("size of the text", () => {
  const scaleOf = (canvas: Element) =>
    Number(/scale\(([\d.]+)\)/.exec(canvas.getAttribute("style")!)![1]);

  it("pipeline_text_is_12_px_at_the_lowest_zoom", async () => {
    const { container } = render(<PipelineEditor />);
    await add("Merge");
    const canvas = container.querySelector(".react-flow__viewport")!;
    const zoomOut = screen.getByRole("button", { name: "Zoom out" });
    for (let click = 0; click < 10; click += 1) await userEvent.click(zoomOut);

    const text = container.querySelector<HTMLElement>(".react-flow__node [data-node-text]")!;
    await waitFor(() => expect(scaleOf(canvas)).toBeLessThan(1));
    expect(parseFloat(text.style.fontSize) * scaleOf(canvas)).toBeGreaterThanOrEqual(12);
  });

  it("the whole flow of 30 steps keeps the text at 12 px", async () => {
    const { container } = render(<PipelineEditor />);
    act(() => {
      const nodes = Array.from({ length: 30 }, (_, index) => ({
        ...(PRESET_1_1_0.nodes[1] as unknown as PipelineEditorNode),
        id: `n${index}`,
        position: { x: index * 300, y: 0 },
      }));
      store().loadGraph(nodes, []);
    });
    await userEvent.click(screen.getByRole("button", { name: "Whole flow" }));

    const text = container.querySelector<HTMLElement>(".react-flow__node [data-node-text]")!;
    const canvas = container.querySelector(".react-flow__viewport")!;
    await waitFor(() => expect(scaleOf(canvas)).toBeLessThan(1));
    expect(parseFloat(text.style.fontSize) * scaleOf(canvas)).toBeGreaterThanOrEqual(12);
  });
});

describe("the names of the canvas follow the language", () => {
  it("in Slovak no name of the library stays English", async () => {
    await i18n.changeLanguage("sk");
    render(<PipelineEditor />);

    for (const name of ["Priblížiť", "Oddialiť", "Celý postup"]) {
      expect(screen.getByRole("button", { name })).toBeInTheDocument();
    }
    expect(screen.queryByText(/Press enter or space/)).not.toBeInTheDocument();
  });
});

describe("Delete on the keyboard", () => {
  it("removes the selected step and its connections", async () => {
    const { container } = render(<PipelineEditor />);
    await openPreset();
    const node = container.querySelector<HTMLElement>('[data-id="compress"]')!;
    act(() => node.focus());
    await userEvent.keyboard("{Enter}{Delete}");

    await waitFor(() => expect(store().nodes.map((n) => n.id)).toEqual(["open", "save"]));
    expect(store().edges).toEqual([]);
  });

  it("deletes text and no step while the user types in the settings", async () => {
    const { container } = render(<PipelineEditor />);
    await openPreset();
    const node = container.querySelector<HTMLElement>('[data-id="save"]')!;
    act(() => node.focus());
    await userEvent.keyboard("{Enter}");
    const template = await screen.findByLabelText(/Name template/);
    await userEvent.click(template);
    await userEvent.keyboard("{Backspace}{Delete}");

    expect(store().nodes).toHaveLength(3);
    expect(template).toHaveValue("{stem}.pd");
  });
});
