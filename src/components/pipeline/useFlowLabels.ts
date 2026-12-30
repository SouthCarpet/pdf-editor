import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { AriaLabelConfig } from "@xyflow/react";

/** The names and the help texts that the canvas library shows or reads out. */
export function useFlowLabels(): Partial<AriaLabelConfig> {
  const { t } = useTranslation("pipeline");
  return useMemo(
    () => ({
      "node.a11yDescription.default": t("canvas.step_keys"),
      "node.a11yDescription.keyboardDisabled": t("canvas.step_keys"),
      "node.a11yDescription.ariaLiveMessage": () => t("canvas.moved"),
      "edge.a11yDescription.default": t("canvas.connection_keys"),
      "controls.ariaLabel": t("canvas.view"),
      "controls.zoomIn.ariaLabel": t("workspace:zoom_in"),
      "controls.zoomOut.ariaLabel": t("workspace:zoom_out"),
      "controls.fitView.ariaLabel": t("canvas.whole_flow"),
      "controls.interactive.ariaLabel": t("canvas.lock"),
      "minimap.ariaLabel": t("canvas.map"),
      "handle.ariaLabel": t("canvas.dot"),
    }),
    [t]
  );
}
