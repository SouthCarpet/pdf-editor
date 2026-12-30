// Phase 14 Task 75: Pipeline Editor canvas.
//
// Three columns:
//   left   = NodePalette (Phase 14)
//   center = xyflow canvas (this file)
//   right  = SidePanel: the selected step or connection, or the whole flow
//
// The presets and "Run" are in a bar above the canvas, so they never lie over
// a step. The editor fills its parent, and the page never scrolls.
//
// Kaliber r4 (plan 119 K3b): the graph is a data screen (R34 b). The canvas is
// the lead element, on the well colour; panels sit on the sheet with one
// hairline. xyflow reads its colours from --xy-* custom properties, so every
// one of them is set here from a Kaliber token. No shadow, no own colour.
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { TriangleAlert } from "lucide-react";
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
import { PipelineNodeView } from "./PipelineNodeView";
import { PipelineRunDialog } from "./PipelineRunDialog";
import { PipelinePresetBar } from "./PipelinePresetBar";
import { SidePanel } from "./SidePanel";
import { WarningEdge } from "./WarningEdge";
import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";
import { useSignatureStore } from "@/stores/signatureStore";
import { nodeKindByKey, type NodeKindMeta } from "@/pipeline/nodeKinds";
import { selectedNodeAfterChanges } from "@/pipeline/selection";
import { sourceOfNewStep } from "@/pipeline/flowLines";
import { LOWEST_ZOOM, NODE_HEIGHT, NODE_WIDTH, newNodePlace } from "@/pipeline/canvasLayout";
import { useFlowLabels } from "./useFlowLabels";
import { useFlowLines } from "./useFlowLines";
import { usePartsStop } from "./useRunStops";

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

/** The removed step or connection had the focus, so the panel takes it. */
const removesOne = (changes: { type: string }[]) =>
  changes.some((change) => change.type === "remove");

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
  const selectEdge = usePipelineStore((s) => s.selectEdge);

  const [showRun, setShowRun] = useState(false);
  // A new number starts the canvas again, and a new canvas shows the whole flow.
  const [canvasNumber, setCanvasNumber] = useState(0);
  const showWholeFlow = () => setCanvasNumber((number) => number + 1);
  const { setCenter, getZoom, fitView } = useReactFlow();
  const panel = useRef<HTMLElement>(null);
  const labels = useFlowLabels();
  const partsStop = usePartsStop();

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
      if (removesOne(changes)) panel.current?.focus();
    },
    [applyNodeChangesAction, setSelected, selectedNodeId]
  );

  const onEdgesChange = useCallback(
    (changes: EdgeChange[]) => {
      applyEdgeChangesAction(changes);
      if (removesOne(changes)) panel.current?.focus();
    },
    [applyEdgeChangesAction]
  );

  const onConnect = useCallback<OnConnect>(
    (connection: Connection) => connectAction(connection),
    [connectAction]
  );

  // A new OCR step starts with an installed language (`nodeKinds.ts`).
  useOcrBackends();
  // A Stamp step shows the name of its stamp, or that the stamp is gone.
  const loadStamps = useSignatureStore((s) => s.load);
  useEffect(() => void loadStamps(), [loadStamps]);

  function handleAddNode(kind: NodeKindMeta) {
    const id = crypto.randomUUID();
    const source = sourceOfNewStep(kind.key, nodes, edges, selectedNodeId)?.id;
    const position = newNodePlace(nodes, source ?? selectedNodeId);
    const data = { kind: kind.key, config: kind.defaultPayload(), label: kind.label };
    addNodeAction({ id, type: "pipeline_node", position, data }, source);
    setSelected(id);
    const middle = { x: position.x + NODE_WIDTH / 2, y: position.y + NODE_HEIGHT / 2 };
    void setCenter(middle.x, middle.y, { zoom: getZoom() });
  }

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

  const lines = useFlowLines();
  const liveEdges = useMemo(() => {
    const words = new Map(lines.map((line) => [line.id, line]));
    return edges.map((edge) => ({
      ...edge,
      type: "preservation" as const,
      ariaLabel: words.get(edge.id)?.name,
      data: { ...edge.data, warning: words.get(edge.id)?.warning },
    }));
  }, [lines, edges]);

  function showConnection(id: string) {
    const edge = edges.find((each) => each.id === id);
    const ends = nodes.filter((node) => node.id === edge?.source || node.id === edge?.target);
    selectEdge(id);
    panel.current?.focus();
    void fitView({ nodes: ends, maxZoom: 1, padding: 0.2 });
  }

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
        {/* Always there, so a screen reader hears a text that comes later. */}
        <div role="status">
          {partsStop && (
            <div className="k-alert k-alert--warning m-2">
              <TriangleAlert className="k-alert-icon h-4 w-4" aria-hidden="true" />
              <p className="k-alert-body">{partsStop}</p>
            </div>
          )}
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
      <SidePanel
        panelRef={panel}
        onArranged={showWholeFlow}
        onShowConnection={showConnection}
      />
    </div>
  );
}
