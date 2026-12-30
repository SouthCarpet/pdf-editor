import { useTranslation } from "react-i18next";
import { usePipelineStore } from "@/stores/pipelineStore";

/** Each reason why this flow cannot run, as one sentence. Rust stops such a
 * run before its first file too; here the user reads it before the choice of
 * the files. */
export function useRunStops(): string[] {
  const { t } = useTranslation("pipeline");
  const hasWatermark = usePipelineStore((s) => s.nodes.some((n) => n.data.kind === "watermark"));
  return hasWatermark ? [t("errors:pipeline_watermark")] : [];
}
