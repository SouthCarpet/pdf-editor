// Phase 14 Task 75: Custom xyflow node renderer, Kaliber r4 (plan 119 K3b).
//
// One renderer for every NodeKind. Renders the label + a one-line summary
// of the current config. The input is at the left and the output at the right,
// so the flow reads as a line of text (plan 177 A6, controller call 22).
// Colours are tokens only. A selected node has three cues and no shadow: the
// accent frame, the selected fill and the bold label.
import { Handle, Position, type NodeProps } from "@xyflow/react";
import { useTranslation } from "react-i18next";
import type { PipelineEditorNode } from "@/stores/pipelineStore";
import { useSignatureStore } from "@/stores/signatureStore";
import { nodeKindByKey } from "@/pipeline/nodeKinds";
import { translateNodeLabel } from "@/pipeline/nodeLabels";
import { NODE_HEIGHT, NODE_TEXT_PX, NODE_WIDTH } from "@/pipeline/canvasLayout";

export function PipelineNodeView({ data, selected }: NodeProps<PipelineEditorNode>) {
  const { t } = useTranslation("pipeline");
  const meta = nodeKindByKey(data.kind);
  // The summary of a Stamp step has the name of the stamp.
  useSignatureStore((s) => s.items);
  return (
    <div
      style={{ width: NODE_WIDTH, height: NODE_HEIGHT, fontSize: NODE_TEXT_PX }}
      data-node-text
      className={`rounded-md border p-2 leading-tight ${
        selected
          ? "border-[var(--color-accent)] bg-[var(--color-surface-selected)]"
          : "border-[var(--color-border-strong)] bg-[var(--color-surface-raised)] hover:bg-[var(--color-surface-hover)]"
      }`}
    >
      {data.kind !== "open_file" && <Handle type="target" position={Position.Left} />}
      <div className={`truncate ${selected ? "font-bold" : "font-semibold"}`}>
        {translateNodeLabel(t, data.kind)}
      </div>
      <div className="mt-0.5 truncate text-[var(--color-text-muted)]">
        {meta.summary(data.config, t) || t("default_config")}
      </div>
      {data.kind !== "save" && <Handle type="source" position={Position.Right} />}
    </div>
  );
}
