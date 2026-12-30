// Plan 177 A3, part P1b: a change of the language changes each text of the
// Pipeline page at once, and the entered values stay. A saved pipeline does not
// change with the language. Oracle: the rows of the brief "States and damaged
// input" and the point "a stored value and the file format never change".
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ReactFlowProvider, type NodeProps } from "@xyflow/react";
import i18n from "@/i18n";

const fakes = vi.hoisted(() => ({
  pipelinePresetList: vi.fn(),
  pipelinePresetCreate: vi.fn(),
  pipelinePresetDelete: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: fakes }));

import { nodeKindByKey, payloadToRust, type NodeKindKey, type NodeKindPayload } from "@/pipeline/nodeKinds";
import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";
import { NodeConfigPanel } from "../NodeConfigPanel";
import { NodePalette } from "../NodePalette";
import { PipelineNodeView } from "../PipelineNodeView";
import { PipelinePresetBar } from "../PipelinePresetBar";

/** A node as the editor makes it: the stored label is the English one. */
function editorNode(kind: NodeKindKey, config?: NodeKindPayload): PipelineEditorNode {
  const meta = nodeKindByKey(kind);
  return {
    id: `${kind}-1`,
    type: "pipeline_node",
    position: { x: 0, y: 0 },
    data: { kind, config: config ?? meta.defaultPayload(), label: meta.label },
  } as PipelineEditorNode;
}

function nodeView(node: PipelineEditorNode) {
  const props = { id: node.id, data: node.data, selected: false } as unknown as NodeProps<PipelineEditorNode>;
  return (
    <ReactFlowProvider>
      <PipelineNodeView {...props} />
    </ReactFlowProvider>
  );
}

const inLanguage = (language: string) => act(() => i18n.changeLanguage(language));

beforeEach(async () => {
  await i18n.changeLanguage("sk");
  vi.clearAllMocks();
  usePipelineStore.setState({ nodes: [], edges: [] });
});

describe("an open Pipeline page follows the language", () => {
  it("renames the steps of the node list", async () => {
    render(<NodePalette onAdd={() => {}} />);
    expect(screen.getByRole("button", { name: "Zlúčiť" })).toBeInTheDocument();

    await inLanguage("en-GB");

    expect(screen.getByRole("button", { name: "Merge" })).toBeInTheDocument();
  });

  it.each([
    ["merge", undefined, "všetky vstupy -> jeden PDF", "all inputs -> one PDF"],
    ["split", { kind: "split", options: { ranges: [{ from: 1, to: 2 }, { from: 3, to: 4 }] } }, "2 rozsahy", "2 ranges"],
    ["organize_delete", { kind: "organize_delete", pages: [1, 2, 3, 4, 5] }, "5 strán", "5 pages"],
  ] as const)("rewrites the summary of a %s step", async (kind, config, sk, en) => {
    render(nodeView(editorNode(kind, config as NodeKindPayload | undefined)));
    expect(screen.getByText(sk)).toBeInTheDocument();

    await inLanguage("en-GB");

    expect(screen.getByText(en)).toBeInTheDocument();
  });

  it("rewrites the open node panel and keeps the entered page", async () => {
    usePipelineStore.setState({ nodes: [editorNode("crop")] });
    function Panel() {
      return <NodeConfigPanel node={usePipelineStore((s) => s.nodes[0])} onRemoved={() => {}} />;
    }
    const user = userEvent.setup();
    render(<Panel />);
    const sample = "Vzorová strana pre automatické zistenie (0 = prvá strana)";
    await user.clear(screen.getByRole("spinbutton", { name: sample }));
    await user.type(screen.getByRole("spinbutton", { name: sample }), "3");

    await inLanguage("en-GB");

    const sampleInEnglish = "Sample page for automatic detection (0 = first page)";
    expect(screen.getByRole("spinbutton", { name: sampleInEnglish })).toHaveValue(3);
    expect(screen.queryByText("Automaticky zistiť oblasť orezu")).not.toBeInTheDocument();
    expect(screen.getByText("Detect the crop box automatically")).toBeInTheDocument();
  });
});

describe("a saved pipeline and the language", () => {
  const steps = () => [
    editorNode("merge"),
    editorNode("watermark"),
    editorNode("compress"),
  ];
  const asRun = (nodes: PipelineEditorNode[]) => nodes.map((n) => payloadToRust(n.data.config));

  const presetList = (graph_json: string) =>
    fakes.pipelinePresetList.mockResolvedValue({
      status: "ok",
      data: [{ id: 1, name: "Saved", description: null, graph_json }],
    });

  async function load(user: ReturnType<typeof userEvent.setup>, buttonName: string) {
    render(<PipelinePresetBar />);
    await user.click(screen.getByRole("button", { name: buttonName }));
    await screen.findByText("Saved");
    // The button that opens the list and the button of the row have one name.
    await user.click(screen.getAllByRole("button", { name: buttonName }).at(-1)!);
  }

  it("is saved in Slovak with the English labels and runs the same in English", async () => {
    usePipelineStore.setState({ nodes: steps() });
    fakes.pipelinePresetList.mockResolvedValue({ status: "ok", data: [] });
    fakes.pipelinePresetCreate.mockResolvedValue({ status: "ok", data: 1 });
    const user = userEvent.setup();
    const saving = render(<PipelinePresetBar />);
    await user.click(screen.getByRole("button", { name: "Uložiť predvoľbu" }));
    await user.type(screen.getByRole("textbox", { name: "Názov predvoľby" }), "Saved");
    await user.click(screen.getByRole("button", { name: "Uložiť" }));
    await waitFor(() => expect(fakes.pipelinePresetCreate).toHaveBeenCalled());
    const graph = fakes.pipelinePresetCreate.mock.calls[0][0].graph_json as string;
    saving.unmount();
    usePipelineStore.setState({ nodes: [], edges: [] });

    await i18n.changeLanguage("en-GB");
    presetList(graph);
    await load(user, "Load preset");

    await waitFor(() => expect(usePipelineStore.getState().nodes).toHaveLength(3));
    const loaded = usePipelineStore.getState().nodes;
    expect(JSON.parse(graph).nodes.map((n: PipelineEditorNode) => n.data.label)).toEqual([
      "Merge",
      "Watermark",
      "Compress",
    ]);
    expect(loaded.map((n) => n.data.label)).toEqual(["Merge", "Watermark", "Compress"]);
    expect(asRun(loaded)).toEqual(asRun(steps()));
  });

  it("opens a pipeline that version 1.1.0 saved", async () => {
    presetList(
      '{"nodes":[{"id":"a","type":"pipeline_node","position":{"x":1,"y":2},' +
        '"data":{"kind":"convert_import","config":{"kind":"convert_import","extra_inputs":[]},' +
        '"label":"Convert (to PDF)"}}],"edges":[]}',
    );
    const user = userEvent.setup();

    await load(user, "Načítať predvoľbu");

    await waitFor(() => expect(usePipelineStore.getState().nodes).toHaveLength(1));
    expect(usePipelineStore.getState().nodes[0].data.label).toBe("Convert (to PDF)");
  });

  it.each([
    ["sk", "Načítať predvoľbu", "Predvoľbu sa nepodarilo načítať: Neznámy typ kroku: sign_v9"],
    ["en-GB", "Load preset", "Failed to load preset: Unknown step type: sign_v9"],
  ])("names an unknown step type in the %s message", async (language, button, message) => {
    await i18n.changeLanguage(language);
    presetList(
      '{"nodes":[{"id":"a","type":"pipeline_node","position":{"x":1,"y":2},' +
        '"data":{"kind":"sign_v9","config":{"kind":"sign_v9"},"label":"Sign"}}],"edges":[]}',
    );
    const user = userEvent.setup();

    await load(user, button);

    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(usePipelineStore.getState().nodes).toHaveLength(0);
  });

  // The project page runs a preset without a load in the editor.
  it("refuses to run a step type that it does not know, by name", () => {
    expect(() => payloadToRust({ kind: "sign_v9" } as unknown as NodeKindPayload)).toThrow(
      expect.objectContaining({ name: "UnknownNodeKind", kind: "sign_v9" }),
    );
  });
});
