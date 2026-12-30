// The right side of the Pipeline: the selected step, the selected connection,
// or the whole flow when nothing is selected.
import type { RefObject } from "react";
import { TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { placesLeftToRight } from "@/pipeline/canvasLayout";
import { usePipelineStore } from "@/stores/pipelineStore";
import { NodeConfigPanel } from "./NodeConfigPanel";
import { useFlowLines, type FlowLine } from "./useFlowLines";

interface Props {
  /** Gets the focus when the thing that had it goes away. */
  panelRef: RefObject<HTMLElement | null>;
  onArranged: () => void;
  onShowConnection: (id: string) => void;
}

export function SidePanel({ panelRef, onArranged, onShowConnection }: Props) {
  const { t } = useTranslation("pipeline");
  const step = usePipelineStore((s) => s.nodes.find((node) => node.id === s.selectedNodeId));
  const connectionId = usePipelineStore((s) => s.edges.find((edge) => edge.selected)?.id);
  const lines = useFlowLines();
  const connection = lines.find((line) => line.id === connectionId);
  const focusPanel = () => panelRef.current?.focus();

  function content() {
    if (step) return <NodeConfigPanel node={step} onRemoved={focusPanel} />;
    if (connection) return <Connection line={connection} onRemoved={focusPanel} />;
    return <WholeFlow lines={lines} onArranged={onArranged} onShow={onShowConnection} />;
  }

  return (
    <section
      ref={panelRef}
      tabIndex={-1}
      aria-label={t("editor.panel")}
      className="flex min-h-0 flex-col gap-3 overflow-y-auto border-l border-[var(--color-border)] bg-[var(--color-surface-raised)] p-3"
    >
      {content()}
    </section>
  );
}

function Connection({ line, onRemoved }: { line: FlowLine; onRemoved: () => void }) {
  const { t } = useTranslation("pipeline");
  const removeEdge = usePipelineStore((s) => s.removeEdge);

  function remove() {
    removeEdge(line.id);
    onRemoved();
  }

  return (
    <>
      <h2 className="text-sm font-semibold text-pretty">{line.name}</h2>
      {line.warning ? (
        <div className="k-alert k-alert--warning">
          <TriangleAlert className="k-alert-icon h-4 w-4" aria-hidden="true" />
          <p className="k-alert-body">{line.warning}</p>
        </div>
      ) : (
        <p className="k-caption">{t("flow.no_warning")}</p>
      )}
      <Button variant="outline" size="sm" className="self-start" onClick={remove}>
        {t("flow.remove_connection")}
      </Button>
    </>
  );
}

interface WholeFlowProps {
  lines: FlowLine[];
  onArranged: () => void;
  onShow: (id: string) => void;
}

function WholeFlow({ lines, onArranged, onShow }: WholeFlowProps) {
  const { t } = useTranslation("pipeline");
  const { nodes, edges, setNodes } = usePipelineStore();
  const warnings = lines.filter((line) => line.warning);

  function arrange() {
    const places = placesLeftToRight(nodes, edges);
    setNodes(nodes.map((node) => ({ ...node, position: places.get(node.id) ?? node.position })));
    onArranged();
  }

  return (
    <>
      <p className="k-caption text-pretty">{t("editor.selection_hint")}</p>
      {nodes.length > 1 && (
        <Button variant="outline" size="sm" className="self-start" onClick={arrange}>
          {t("editor.arrange")}
        </Button>
      )}
      {warnings.length > 0 && (
        <>
          <h2 id="pipeline-warnings-title" className="mt-2 text-sm font-semibold">
            {t("flow.warnings")}
          </h2>
          <ul aria-labelledby="pipeline-warnings-title" className="space-y-2">
            {warnings.map((line) => (
              <li key={line.id}>
                <Button
                  variant="outline"
                  size="sm"
                  className="h-auto w-full items-start justify-start gap-2 py-2 text-left font-normal whitespace-normal"
                  onClick={() => onShow(line.id)}
                >
                  <TriangleAlert
                    className="mt-0.5 h-4 w-4 shrink-0 text-[var(--color-warning)]"
                    aria-hidden="true"
                  />
                  {line.warning}
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}
