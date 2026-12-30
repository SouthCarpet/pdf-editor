// Plan 177 A6, controller calls 37 and 38. Oracle: the text of the two calls
// and their cases in the fix note of round 1.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { startFlowCanvas } from "@/test/flowCanvas";

const fakes = vi.hoisted(() => ({
  pipelinePresetList: vi.fn(),
  listOcrBackends: vi.fn(async () => ({ status: "ok", data: [] })),
  signatureList: vi.fn(async () => ({ status: "ok", data: [] })),
}));
vi.mock("@/bindings", () => ({ commands: fakes }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));

import { commandErrorText } from "@/lib/saveError";
import { savedConfig } from "@/pipeline/savedSteps";
import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";
import { PipelineEditor } from "../PipelineEditor";

const store = () => usePipelineStore.getState();

/** Steps with something to do, so only the lines can stop their flow. */
const CONFIGS = {
  rotate: { kind: "organize_rotate", rotations: [[1, 90]] },
  delete: { kind: "organize_delete", pages: [1] },
  merge: { kind: "merge" },
  save: { kind: "save", dir: "C:\\out", name_template: "{stem}.pdf" },
};

/** `rotate>save` is a line. The part of a name after `_` tells steps of one
 * kind apart. */
function graph(names: string, lines: string) {
  const nodes = names.split(" ").map((id, at) => {
    const config = savedConfig(CONFIGS[id.split("_")[0] as keyof typeof CONFIGS]);
    const data = { kind: config.kind, config, label: config.kind };
    return { id, type: "pipeline_node", position: { x: at * 300, y: 0 }, data };
  });
  const edges = lines
    .split(" ")
    .filter(Boolean)
    .map((line) => {
      const [source, target] = line.split(">");
      return { id: line, source, target };
    });
  return { nodes: nodes as PipelineEditorNode[], edges };
}

function openFlow(names: string, lines: string, selected: string | null = null) {
  const view = render(<PipelineEditor />);
  const { nodes, edges } = graph(names, lines);
  act(() => {
    store().loadGraph(nodes, edges);
    store().setSelected(selected);
  });
  return view;
}

const add = (step: string) => userEvent.click(screen.getByRole("button", { name: step }));

/** Each line as the kinds of its two steps. */
function lines(): string[] {
  const kind = new Map(store().nodes.map((node) => [node.id, node.data.kind]));
  return store().edges.map((edge) => `${kind.get(edge.source)}>${kind.get(edge.target)}`);
}

const PARTS =
  "These steps are in parts of the flow that are not connected: Rotate and Delete pages. " +
  "Connect the parts, or remove the steps that you do not need.";

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  startFlowCanvas();
  store().reset();
});

describe("a flow in two parts", () => {
  const TWO_PARTS = ["rotate save delete save_2", "rotate>save delete>save_2"] as const;

  it("says so on the canvas and in the window that starts the run, and does not run", async () => {
    openFlow(...TWO_PARTS);

    expect(screen.getByRole("status")).toHaveTextContent(PARTS);
    await userEvent.click(screen.getByRole("button", { name: "Run" }));
    const dialog = within(screen.getByRole("dialog", { name: "Run pipeline" }));
    expect(dialog.getByText(PARTS)).toBeVisible();
    expect(dialog.getByRole("button", { name: "Run on files" })).toBeDisabled();
  });

  it("has the sentence that Rust gives for the same flow", () => {
    openFlow(...TWO_PARTS);

    const error = {
      key: "pipeline_parts",
      data: { steps: ["organize_rotate", "organize_delete"] },
    };
    expect(commandErrorText(error)).toBe(PARTS);
  });

  it("names one step of each of three parts, in Slovak too", async () => {
    await i18n.changeLanguage("sk");
    openFlow("rotate delete save", "");

    expect(screen.getByRole("status")).toHaveTextContent(
      "Tieto kroky sú v častiach postupu, ktoré nie sú prepojené: Otočiť, Zmazať strany a Uložiť."
    );
  });

  it.each([
    ["one step alone", "rotate", ""],
    ["a chain", "rotate delete save", "rotate>delete delete>save"],
    [
      "a flow that splits and comes together",
      "merge rotate delete save",
      "merge>rotate merge>delete rotate>save delete>save",
    ],
    ["two starts and one end", "rotate delete save", "rotate>save delete>save"],
    ["one start and two ends", "rotate save save_2", "rotate>save rotate>save_2"],
  ])("does not say it for %s", async (_, names, joined) => {
    openFlow(names, joined);

    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    await userEvent.click(screen.getByRole("button", { name: "Run" }));
    const dialog = within(screen.getByRole("dialog", { name: "Run pipeline" }));
    expect(dialog.getByRole("button", { name: "Run on files" })).toBeEnabled();
  });

  it("of a preset of 1.1.0 opens with all its steps and says why it does not run", async () => {
    const { nodes, edges } = graph(...TWO_PARTS);
    const graph_json = JSON.stringify({ nodes, edges });
    fakes.pipelinePresetList.mockResolvedValue({
      status: "ok",
      data: [{ id: 1, name: "Old", description: null, graph_json }],
    });
    render(<PipelineEditor />);
    await userEvent.click(screen.getByRole("button", { name: "Load preset" }));
    const row = (await screen.findByText("Old")).closest("div.flex.items-start") as HTMLElement;
    await userEvent.click(within(row).getByRole("button", { name: "Load preset" }));

    await waitFor(() => expect(store().nodes).toHaveLength(4));
    expect(lines()).toEqual(["organize_rotate>save", "organize_delete>save"]);
    expect(screen.getByRole("status")).toHaveTextContent(PARTS);
  });
});

describe("a new step", () => {
  it("a_new_step_connects_to_the_selected_step", async () => {
    openFlow("rotate delete", "", "rotate");
    await add("Merge");

    expect(lines()).toEqual(["organize_rotate>merge"]);
    expect(store().nodes.find((node) => node.id === store().selectedNodeId)?.data.kind).toBe(
      "merge"
    );
  });

  // The flow, the selected step, and the lines after "Add Merge".
  it.each([
    [
      "the only step with a free output, when none is selected",
      "rotate delete",
      "rotate>delete",
      null,
      "organize_delete>merge",
    ],
    ["no step, when two have a free output", "rotate delete", "", null, ""],
    ["no step, when the selected one is Save", "rotate save", "rotate>save", "save", ""],
    [
      "no step, when the output of the selected one is taken",
      "rotate delete",
      "rotate>delete",
      "rotate",
      "",
    ],
    ["no step, when only Save has no line out", "rotate save", "rotate>save", null, ""],
  ])("takes its line from %s", async (_, names, joined, selected, wanted) => {
    openFlow(names, joined, selected);
    const before = lines();
    await add("Merge");

    expect(lines()).toEqual([...before, ...(wanted ? [wanted] : [])]);
  });

  it("without a line shows the warning about the parts", async () => {
    openFlow("rotate save", "rotate>save", "save");
    await add("Merge");

    expect(screen.getByRole("status")).toHaveTextContent("not connected: Rotate and Merge.");
  });

  it("is the first one of the flow and has no line", async () => {
    render(<PipelineEditor />);
    await add("Merge");

    expect(store().edges).toEqual([]);
  });

  it("takes no line in when it is Open file", async () => {
    openFlow("rotate", "", "rotate");
    await add("Open file");

    expect(lines()).toEqual([]);
  });

  it("after the selected step was deleted takes the only free output", async () => {
    const { container } = openFlow("rotate delete", "rotate>delete");
    const step = container.querySelector<HTMLElement>('[data-id="delete"]')!;
    act(() => step.focus());
    await userEvent.keyboard("{Enter}{Delete}");
    await waitFor(() => expect(store().nodes).toHaveLength(1));
    await add("Merge");

    expect(lines()).toEqual(["organize_rotate>merge"]);
  });

  it("stands to the right of the step that gives the line", async () => {
    openFlow("save rotate", "");
    act(() =>
      store().setNodes(
        store().nodes.map((node) => ({
          ...node,
          position: { x: node.id === "save" ? 900 : 0, y: node.id === "save" ? 200 : 0 },
        }))
      )
    );
    await add("Merge");

    expect(store().nodes.at(-1)!.position).toEqual({ x: 280, y: 0 });
  });
});

describe("with no pointer", () => {
  const press = async (step: string) => {
    act(() => screen.getByRole("button", { name: step }).focus());
    await userEvent.keyboard("{Enter}");
  };

  it("a_flow_of_three_steps_with_the_keyboard_alone", async () => {
    render(<PipelineEditor />);
    await press("Merge");
    await press("Compress");
    await press("Save");

    expect(lines()).toEqual(["merge>compress", "compress>save"]);
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  it("a step goes after the one that Enter selects on the canvas", async () => {
    const { container } = openFlow("rotate delete", "");
    act(() => container.querySelector<HTMLElement>('[data-id="rotate"]')!.focus());
    await userEvent.keyboard("{Enter}");
    await press("Merge");

    expect(lines()).toEqual(["organize_rotate>merge"]);
  });
});
