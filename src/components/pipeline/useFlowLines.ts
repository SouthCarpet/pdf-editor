import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { translateNodeLabel } from "@/pipeline/nodeLabels";
import { lostArtifacts } from "@/pipeline/preservation";
import { usePipelineStore } from "@/stores/pipelineStore";
import { useArtifactNames } from "./useArtifactNames";

/** One connection in words. */
export interface FlowLine {
  id: string;
  /** From which step to which. */
  name: string;
  /** What the second step can remove, as one sentence. */
  warning: string | null;
}

/** The one place that says a warning of the flow: the line, the panel and the
 * run dialog show the same sentence. */
export function useFlowLines(): FlowLine[] {
  const { t } = useTranslation("pipeline");
  const nodes = usePipelineStore((s) => s.nodes);
  const edges = usePipelineStore((s) => s.edges);
  const artifactNames = useArtifactNames();
  return useMemo(() => {
    const steps = new Map(nodes.map((node) => [node.id, node.data]));
    return edges.flatMap(({ id, source, target }) => {
      const [first, second] = [steps.get(source), steps.get(target)];
      if (!first || !second) return [];
      const ends = {
        from: translateNodeLabel(t, first.kind),
        to: translateNodeLabel(t, second.kind),
      };
      const lost = lostArtifacts(first.config, second.config);
      const warning =
        lost.length > 0 ? t("flow.warning", { ...ends, artifacts: artifactNames(lost) }) : null;
      return [{ id, name: t("flow.connection", ends), warning }];
    });
  }, [t, nodes, edges, artifactNames]);
}
