import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { usePipelineStore } from "@/stores/pipelineStore";
import { useSignatureStore } from "@/stores/signatureStore";
import { choosesNothing } from "@/components/tools/options/defaults";
import type { NodeKindPayload } from "@/pipeline/nodeKinds";
import { readPageList } from "@/lib/pageList";
import { firstStepOfEachPart } from "@/pipeline/flowLines";
import { partsText } from "@/pipeline/nodeLabels";

/** Why a Stamp step with this stamp cannot run, or null. */
export function useStampStop(): (stamp: string) => string | null {
  const { t } = useTranslation("pipeline");
  const isLoaded = useSignatureStore((s) => s.loaded);
  const pictures = useSignatureStore((s) => s.items);
  return useCallback(
    (stamp) => {
      if (stamp === "") return t("errors:pipeline_stamp_none");
      const isThere = pictures.some((item) => item.id === stamp && item.kind === "stamp");
      // A list that the app could not read says nothing about one stamp.
      return isThere || !isLoaded ? null : t("errors:pipeline_stamp_gone");
    },
    [t, isLoaded, pictures]
  );
}

/** Why this step cannot run, or null. A step with an empty list gave its files
 * back as they were in 1.1.0, and said that it was done. */
export function useStepStop(): (config: NodeKindPayload) => string | null {
  const { t } = useTranslation("pipeline");
  const stampStop = useStampStop();
  return useCallback(
    (config) => {
      switch (config.kind) {
        case "watermark":
          return t("errors:pipeline_watermark");
        case "stamp":
          return stampStop(config.options.stamp);
        case "optimize":
          return choosesNothing(config.options) ? t("errors:pipeline_optimize_none") : null;
        case "split":
          return config.options.ranges.length === 0 ? t("errors:pipeline_split_none") : null;
        case "extract":
          return readPageList(config.options.pageInput).pages ? null : t("errors:pipeline_extract_none");
        case "organize_rotate":
          return config.rotations.length === 0 ? t("errors:pipeline_rotate_none") : null;
        case "organize_delete":
          return config.pages.length === 0 ? t("errors:pipeline_delete_none") : null;
        case "organize_reorder":
          return config.new_order.length === 0 ? t("errors:pipeline_reorder_none") : null;
        default:
          return null;
      }
    },
    [t, stampStop]
  );
}

/** Why a flow whose parts are not connected cannot run, or null. */
export function usePartsStop(): string | null {
  const { t, i18n } = useTranslation("pipeline");
  const nodes = usePipelineStore((s) => s.nodes);
  const edges = usePipelineStore((s) => s.edges);
  const parts = firstStepOfEachPart(nodes, edges);
  if (parts.length < 2) return null;
  return partsText(t, i18n.language, parts.map((step) => step.data.kind));
}

/** Each reason why this flow cannot run, as one sentence. Rust stops such a
 * run before its first file too; here the user reads it before the choice of
 * the files. */
export function useRunStops(): string[] {
  const nodes = usePipelineStore((s) => s.nodes);
  const stepStop = useStepStop();
  const partsStop = usePartsStop();
  const stops = [partsStop, ...nodes.map((node) => stepStop(node.data.config))];
  return [...new Set(stops.filter((stop) => stop !== null))];
}
