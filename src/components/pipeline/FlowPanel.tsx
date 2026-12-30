// The right side of the Pipeline while no step is selected.
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { placesLeftToRight } from "@/pipeline/canvasLayout";
import { usePipelineStore } from "@/stores/pipelineStore";

export function FlowPanel({ onArranged }: { onArranged: () => void }) {
  const { t } = useTranslation("pipeline");
  const { nodes, edges, setNodes } = usePipelineStore();

  function arrange() {
    const places = placesLeftToRight(nodes, edges);
    setNodes(nodes.map((node) => ({ ...node, position: places.get(node.id) ?? node.position })));
    onArranged();
  }

  return (
    <div className="space-y-3 overflow-y-auto border-l border-[var(--color-border)] bg-[var(--color-surface-raised)] p-3">
      <p className="k-caption text-pretty">{t("editor.selection_hint")}</p>
      {nodes.length > 1 && (
        <Button variant="outline" size="sm" onClick={arrange}>
          {t("editor.arrange")}
        </Button>
      )}
    </div>
  );
}
