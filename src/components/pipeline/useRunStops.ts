import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { usePipelineStore } from "@/stores/pipelineStore";
import { useSignatureStore } from "@/stores/signatureStore";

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

/** Each reason why this flow cannot run, as one sentence. Rust stops such a
 * run before its first file too; here the user reads it before the choice of
 * the files. */
export function useRunStops(): string[] {
  const { t } = useTranslation("pipeline");
  const nodes = usePipelineStore((s) => s.nodes);
  const stampStop = useStampStop();
  const stops = nodes.map(({ data: { config } }) => {
    if (config.kind === "watermark") return t("errors:pipeline_watermark");
    return config.kind === "stamp" ? stampStop(config.options.stamp) : null;
  });
  return [...new Set(stops.filter((stop) => stop !== null))];
}
