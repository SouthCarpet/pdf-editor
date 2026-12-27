// Plan 177 A5, controller call 29: one line about the signatures of the
// document on screen. It stands in the footer, which has its place on every
// screen, so a late answer moves no page and covers nothing.
import { useRouterState } from "@tanstack/react-router";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import type { SignatureState } from "@/bindings";
import { useSignatureState, type SignedFile } from "@/hooks/useSignatureState";
import { useDocuments } from "@/stores/documentStore";

const FOUND: Record<SignatureState, (t: TFunction<"workspace">) => string> = {
  unchanged: (t) => t("signature_line.unchanged"),
  added_after: (t) => t("signature_line.added_after"),
  changed: (t) => t("signature_line.changed"),
  cannot_check: (t) => t("signature_line.cannot_check"),
};

/** The text about the document on screen. Null when it has no signature. */
export function useSignatureLine(): string | null {
  const { t } = useTranslation("workspace");
  const isWorkspace = useRouterState({
    select: (state) => state.location.pathname.startsWith("/workspace/"),
  });
  const activeDocId = useDocuments((state) => state.activeDocId);
  const file = useSignatureState(isWorkspace ? activeDocId : null);
  return file && `${FOUND[file.state](t)} ${whereEditsGo(file, t)}`;
}

function whereEditsGo({ takesEdits }: SignedFile, t: TFunction<"workspace">): string {
  return takesEdits ? t("signature_line.edits_here") : t("signature_line.edits_to_copy");
}
