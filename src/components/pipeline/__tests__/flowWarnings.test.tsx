// Plan 177 A6, part P, controller call 24: a warning of the flow is a sentence.
// Oracle: the call and the table of states in the brief.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { startFlowCanvas } from "@/test/flowCanvas";

vi.mock("@/bindings", () => ({
  commands: {
    listOcrBackends: vi.fn(async () => ({ status: "ok", data: [] })),
    signatureList: vi.fn(async () => ({ status: "ok", data: [] })),
  },
}));

import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";
import type { NodeKindKey, NodeKindPayload } from "@/pipeline/nodeKinds";
import { PipelineEditor } from "../PipelineEditor";

const store = () => usePipelineStore.getState();

const step = (id: string, config: { kind: NodeKindKey }, x: number): PipelineEditorNode => ({
  id,
  type: "pipeline_node",
  position: { x, y: 0 },
  data: { kind: config.kind, config: config as NodeKindPayload, label: config.kind },
});

const FLOW = {
  nodes: [
    step("open", { kind: "open_file", paths: [] } as never, 0),
    step("merge", { kind: "merge" }, 300),
    step("save", { kind: "save", dir: "C:\\out", name_template: "{stem}.pdf" } as never, 600),
  ],
  edges: [
    { id: "lossy", source: "open", target: "merge" },
    { id: "calm", source: "merge", target: "save" },
  ],
};
const SENTENCE =
  "From “Open file” to “Merge”: the second step can remove bookmarks, the PDF/A standard, fast web view.";

const show = (graph: typeof FLOW) => {
  const view = render(<PipelineEditor />);
  act(() => store().loadGraph(graph.nodes, graph.edges));
  return view;
};
const panel = () => screen.getByRole("region", { name: "Settings" });
const selectedEdges = () =>
  store()
    .edges.filter((edge) => edge.selected)
    .map((edge) => edge.id);

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  startFlowCanvas();
  store().reset();
});

describe("nothing is selected", () => {
  it("the panel lists each warning of the flow as one sentence", () => {
    show(FLOW);

    const rows = within(within(panel()).getByRole("list", { name: "Warnings" })).getAllByRole(
      "button"
    );
    expect(rows.map((row) => row.textContent)).toEqual([SENTENCE]);
  });

  it("a flow that loses nothing has no list", () => {
    show({ nodes: FLOW.nodes, edges: [FLOW.edges[1]] });

    expect(within(panel()).queryByRole("list")).not.toBeInTheDocument();
  });

  it("a click on a sentence goes to its connection", async () => {
    show(FLOW);
    await userEvent.click(within(panel()).getByRole("button", { name: SENTENCE }));

    expect(selectedEdges()).toEqual(["lossy"]);
    expect(within(panel()).getByText(SENTENCE)).toBeVisible();
    expect(panel()).toHaveFocus();
  });
});

describe("a connection is selected", () => {
  it("Remove connection takes it out and keeps the steps", async () => {
    show(FLOW);
    await userEvent.click(within(panel()).getByRole("button", { name: SENTENCE }));
    await userEvent.click(within(panel()).getByRole("button", { name: "Remove connection" }));

    expect(store().edges.map((edge) => edge.id)).toEqual(["calm"]);
    expect(store().nodes).toHaveLength(3);
    expect(panel()).toHaveFocus();
  });

  it("says that it loses nothing when it has no warning", async () => {
    const { container } = show(FLOW);
    const line = container.querySelector<SVGElement>('.react-flow__edge[data-id="calm"]')!;
    act(() => line.focus());
    await userEvent.keyboard("{Enter}");

    expect(await within(panel()).findByText("From “Merge” to “Save”")).toBeVisible();
    expect(within(panel()).getByText("This connection has no warning.")).toBeVisible();
  });

  it("Delete on the keyboard removes it, and the focus goes to the panel", async () => {
    const { container } = show(FLOW);
    const line = container.querySelector<SVGElement>('.react-flow__edge[data-id="calm"]')!;
    act(() => line.focus());
    await userEvent.keyboard("{Enter}{Delete}");

    await waitFor(() => expect(store().edges.map((edge) => edge.id)).toEqual(["lossy"]));
    expect(panel()).toHaveFocus();
  });
});

describe("the mark on the line", () => {
  const mark = () =>
    within(screen.getByTestId("rf__wrapper")).getByRole("button", { name: SENTENCE });

  it("pipeline_warning_mark_has_the_sentence_as_its_name", () => {
    show(FLOW);

    expect(mark()).toHaveAttribute("title", SENTENCE);
  });

  it("opens the warning with the keyboard", async () => {
    show(FLOW);
    act(() => mark().focus());
    await userEvent.keyboard("{Enter}");

    expect(selectedEdges()).toEqual(["lossy"]);
    expect(within(panel()).getByText(SENTENCE)).toBeVisible();
  });
});

it("the run dialog has the same sentence", async () => {
  show(FLOW);
  await userEvent.click(screen.getByRole("button", { name: "Run" }));

  expect(within(screen.getByRole("dialog")).getByText(SENTENCE)).toBeVisible();
});

it("a removed step takes its warnings with it", () => {
  show(FLOW);
  act(() => store().removeNode("merge"));

  expect(within(panel()).queryByRole("list")).not.toBeInTheDocument();
});

it("the sentence is in the language of the app", async () => {
  await i18n.changeLanguage("sk");
  show(FLOW);

  expect(
    screen.getAllByRole("button", {
      name: "Z kroku „Otvoriť súbor“ do kroku „Zlúčiť“: druhý krok môže odstrániť záložky, normu PDF/A, rýchle zobrazenie na webe.",
    })
  ).toHaveLength(2);
});
