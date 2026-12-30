import type { TFunction } from "i18next";
import type { ProgressText } from "@/bindings";
import { UnknownNodeKind, type NodeKindKey } from "./nodeKinds";

/** The text of an error from the load of a saved pipeline. */
export function presetErrorText(t: TFunction, error: unknown): string {
  if (error instanceof UnknownNodeKind) return t("pipeline:unknown_node_kind", { kind: error.kind });
  return String(error);
}

/** Why a flow whose parts are not connected does not run. */
export function partsText(t: TFunction, language: string, kinds: NodeKindKey[]): string {
  const names = kinds.map((kind) => translateNodeLabel(t, kind));
  const steps = new Intl.ListFormat(language, { type: "conjunction" }).format(names);
  return t("errors:pipeline_parts", { steps });
}

/** The sentence for what Rust says about a running pipeline. */
export function progressText(t: TFunction, text: ProgressText): string {
  switch (text.code) {
    case "pipeline_starting":
      return t("pipeline:progress.starting");
    case "pipeline_node":
      return t("pipeline:progress.node", {
        step: text.step,
        steps: text.steps,
        kind: translateNodeLabel(t, text.kind as NodeKindKey),
      });
    case "pipeline_complete":
      return t("pipeline:progress.complete");
    case "outputs_written":
      return t("pipeline:progress.wrote", { count: text.count });
    case "processing_files":
      return t("pipeline:progress.processing", { count: text.count });
    case "file":
      return `[${text.step}/${text.steps}] ${text.name}`;
    case "no_pdf_files":
      return t("pipeline:progress.no_pdf_files");
    case "finished":
      return t("pipeline:progress.finished", { succeeded: text.succeeded, failed: text.failed });
  }
}

export function translateNodeLabel(t: TFunction, key: NodeKindKey): string {
  switch (key) {
    case "stamp":
      return t("pipeline:nodes.stamp");
    case "open_file":
      return t("pipeline:nodes.open_file");
    case "merge":
      return t("common:tools.merge");
    case "convert_import":
      return t("common:tools.convert_import");
    case "compress":
      return t("common:tools.compress");
    case "optimize":
      return t("common:tools.optimize");
    case "unlock":
      return t("common:tools.unlock");
    case "split":
      return t("common:tools.split");
    case "extract":
      return t("common:tools.extract");
    case "crop":
      return t("common:tools.crop");
    case "organize_rotate":
      return t("tools:organize.rotate");
    case "organize_delete":
      return t("tools:organize.delete_pages");
    case "organize_reorder":
      return t("tools:organize.reorder");
    case "organize_insert_blank":
      return t("tools:organize.insert_blank");
    case "ocr":
      return t("common:tools.ocr");
    case "convert":
      return t("common:tools.convert_export");
    case "watermark":
      return t("pipeline:nodes.watermark");
    case "save":
      return t("common:save");
  }
}
