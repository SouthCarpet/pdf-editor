// Delta U: reusable Merge options panel.
//
// Merge has no parameters beyond the input file list. In a pipeline node
// the upstream inputs are the merge sources, so this panel renders an
// informational hint.
import { useTranslation } from "react-i18next";

interface Props {
  mode?: "standalone" | "pipeline-node";
}

export function MergeOptions({ mode = "standalone" }: Props) {
  const { t } = useTranslation("tools");
  return (
    <p className="k-caption">
      {mode === "pipeline-node" ? t("merge.node_hint") : t("merge.list_hint")}
    </p>
  );
}
