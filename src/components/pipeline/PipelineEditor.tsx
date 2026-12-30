// Phase 14 Task 75: Pipeline Editor canvas.
//
// Three columns:
//   left   = NodePalette (Phase 14)
//   center = xyflow canvas (this file)
//   right  = NodeConfigPanel when a node is selected
//
// The presets and "Run" are in a bar above the canvas, so they never lie over
// a step. The editor fills its parent, and the page never scrolls.
//
// Kaliber r4 (plan 119 K3b): the graph is a data screen (R34 b). The canvas is
// the lead element, on the well colour; panels sit on the sheet with one
// hairline. xyflow reads its colours from --xy-* custom properties, so every
// one of them is set here from a Kaliber token. No shadow, no own colour.
import { useCallback, useMemo, useState, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import {
  ReactFlow,
  ReactFlowProvider,
  Background,
  Controls,
  MiniMap,
  useReactFlow,
  type Connection,
  type EdgeChange,
  type NodeChange,
  type OnConnect,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";

import { Button } from "@/components/ui/button";
import { useOcrBackends } from "@/hooks/useOcrBackends";
import { NodePalette } from "./NodePalette";
import { FlowPanel } from "./FlowPanel";
import { NodeConfigPanel } from "./NodeConfigPanel";
import { PipelineNodeView } from "./PipelineNodeView";
import { PipelineRunDialog } from "./PipelineRunDialog";
import { PipelinePresetBar } from "./PipelinePresetBar";
import { WarningEdge } from "./WarningEdge";
import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";
import { nodeKindByKey, type NodeKindMeta } from "@/pipeline/nodeKinds";
import { computeEdgeWarnings } from "@/pipeline/preservation";
import { selectedNodeAfterChanges } from "@/pipeline/selection";
import { LOWEST_ZOOM, NODE_HEIGHT, NODE_WIDTH, newNodePlace } from "@/pipeline/canvasLayout";
import { useFlowLabels } from "./useFlowLabels";

const FLOW_STYLE = {
  "--xy-background-color": "var(--color-well)",
  "--xy-background-pattern-color": "var(--color-border)",
  "--xy-edge-stroke": "var(--color-text-muted)",
  "--xy-edge-stroke-selected": "var(--color-accent)",
  "--xy-connectionline-stroke": "var(--color-accent)",
  "--xy-handle-background-color": "var(--color-surface-raised)",
  "--xy-handle-border-color": "var(--color-text-muted)",
  "--xy-node-background-color": "var(--color-surface-raised)",
  "--xy-node-color": "var(--color-text)",
  "--xy-node-border": "1px solid var(--color-border-strong)",
  "--xy-node-boxshadow-hover": "none",
  "--xy-node-boxshadow-selected": "none",
  "--xy-controls-box-shadow": "none",
  "--xy-controls-button-background-color": "var(--color-surface-raised)",
  "--xy-controls-button-background-color-hover": "var(--color-surface-hover)",
  "--xy-controls-button-border-color": "var(--color-border)",
  "--xy-controls-button-color": "var(--color-text)",
  "--xy-controls-button-color-hover": "var(--color-text)",
  "--xy-minimap-background-color": "var(--color-surface-raised)",
  "--xy-minimap-mask-background-color": "color-mix(in oklab, var(--color-background) 70%, transparent)",
  "--xy-minimap-node-background-color": "var(--color-border-strong)",
  "--xy-edge-label-background-color": "var(--color-surface-raised)",
  "--xy-edge-label-color": "var(--color-text)",
  "--xy-attribution-background-color": "var(--color-surface-raised)",
} as CSSProperties;

const NODE_TYPES = {
  pipeline_node: PipelineNodeView,
} as const;

const EDGE_TYPES = {
  preservation: WarningEdge,
} as const;

/** The whole flow, but no step larger than life. The lowest zoom wins. */
const WHOLE_FLOW = { maxZoom: 1, padding: 0.1 } as const;

const DELETE_KEYS = ["Delete", "Backspace"];

export function PipelineEditor() {
  return (
    <ReactFlowProvider>
      <InnerEditor />
    </ReactFlowProvider>
  );
}

function InnerEditor() {
  const { t } = useTranslation("pipeline");
  const nodes = usePipelineStore((s) => s.nodes);
  const edges = usePipelineStore((s) => s.edges);
  const selectedNodeId = usePipelineStore((s) => s.selectedNodeId);
  const setSelected = usePipelineStore((s) => s.setSelected);
  const applyNodeChangesAction = usePipelineStore((s) => s.applyNodeChanges);
  const applyEdgeChangesAction = usePipelineStore((s) => s.applyEdgeChanges);
  const connectAction = usePipelineStore((s) => s.connect);
  const addNodeAction = usePipelineStore((s) => s.addNode);

  const [showRun, setShowRun] = useState(false);
  // A new number starts the canvas again, and a new canvas shows the whole flow.
  const [canvasNumber, setCanvasNumber] = useState(0);
  const showWholeFlow = () => setCanvasNumber((number) => number + 1);
  const { setCenter, getZoom } = useReactFlow();
  const labels = useFlowLabels();

  const onNodesChange = useCallback(
    (changes: NodeChange[]) => {
      applyNodeChangesAction(changes);
      // Switching steps arrives as ONE batch holding the deselect of the old
      // node and the select of the new one, deselect first. Taking the first
      // select-change picked the deselect, cleared the selection and blanked
      // the config panel; clicking the same node again emitted nothing at all
      // (xyflow skips a node it already considers selected), so the panel
      // stayed blank while the node looked selected. Read the whole batch:
      // a node being selected always wins over anything being deselected.
      setSelected(selectedNodeAfterChanges(changes, selectedNodeId));
    },
    [applyNodeChangesAction, setSelected, selectedNodeId]
  );

  const onEdgesChange = useCallback(
    (changes: EdgeChange[]) => applyEdgeChangesAction(changes),
    [applyEdgeChangesAction]
  );

  const onConnect = useCallback<OnConnect>(
    (connection: Connection) => connectAction(connection),
    [connectAction]
  );

  // A new OCR step starts with an installed language (`nodeKinds.ts`).
  useOcrBackends();

  function handleAddNode(kind: NodeKindMeta) {
    const id = crypto.randomUUID();
    const position = newNodePlace(nodes, selectedNodeId);
    addNodeAction({
      id,
      type: "pipeline_node",
      position,
      data: {
        kind: kind.key,
        config: kind.defaultPayload(),
        label: kind.label,
      },
    });
    setSelected(id);
    const middle = { x: position.x + NODE_WIDTH / 2, y: position.y + NODE_HEIGHT / 2 };
    void setCenter(middle.x, middle.y, { zoom: getZoom() });
  }

  const selectedNode: PipelineEditorNode | undefined = useMemo(
    () => nodes.find((n) => n.id === selectedNodeId),
    [nodes, selectedNodeId]
  );

  // Compute label live for the selected node so the canvas badge updates.
  const liveNodes = useMemo<PipelineEditorNode[]>(
    () =>
      nodes.map((n) => {
        const meta = nodeKindByKey(n.data.kind);
        return {
          ...n,
          data: { ...n.data, label: meta.label },
        };
      }),
    [nodes]
  );

  // Delta Y: compute edge warnings client-side and decorate each edge
  // with the matching `data.warnings` array so the custom WarningEdge
  // renders an inline alert badge on conflicting transitions.
  const liveEdges = useMemo(() => {
    const warnings = computeEdgeWarnings(
      nodes.map((n) => ({ id: n.id, config: n.data.config })),
      edges.map((e) => ({ source: e.source, target: e.target }))
    );
    const byKey = new Map(warnings.map((w) => [`${w.from}->${w.to}`, w.artifacts]));
    return edges.map((e) => {
      const key = `${e.source}->${e.target}`;
      const w = byKey.get(key);
      return {
        ...e,
        type: "preservation" as const,
        data: { ...(e.data ?? {}), warnings: w ?? [] },
      };
    });
  }, [nodes, edges]);

  return (
    <div className="grid h-full min-h-0 grid-cols-[176px_minmax(0,1fr)_264px] min-[1200px]:grid-cols-[220px_minmax(0,1fr)_320px]">
      <NodePalette onAdd={handleAddNode} />
      <div className="@container flex min-h-0 flex-col">
        <div className="flex flex-wrap items-center justify-end gap-2 border-b border-[var(--color-border)] bg-[var(--color-surface-raised)] p-2">
          <PipelinePresetBar onLoaded={showWholeFlow} />
          <Button size="sm" onClick={() => setShowRun(true)} disabled={nodes.length === 0}>
            {t("run")}
          </Button>
        </div>
        <ReactFlow
          key={canvasNumber}
          className="min-h-0 flex-1"
          nodes={liveNodes}
          edges={liveEdges}
          onNodesChange={onNodesChange}
          onEdgesChange={onEdgesChange}
          onConnect={onConnect}
          onPaneClick={() => setSelected(null)}
          style={FLOW_STYLE}
          nodeTypes={NODE_TYPES}
          edgeTypes={EDGE_TYPES}
          deleteKeyCode={DELETE_KEYS}
          ariaLabelConfig={labels}
          minZoom={LOWEST_ZOOM}
          fitView
          fitViewOptions={WHOLE_FLOW}
        >
          <Background />
          <Controls fitViewOptions={WHOLE_FLOW} />
          {/* In a narrow window the map would cover the steps. */}
          <MiniMap pannable zoomable className="hidden! @min-[640px]:block!" />
        </ReactFlow>
        <PipelineRunDialog open={showRun} onClose={() => setShowRun(false)} />
      </div>
      {selectedNode ? (
        <NodeConfigPanel node={selectedNode} />
      ) : (
        <FlowPanel onArranged={showWholeFlow} />
      )}
    </div>
  );
}
