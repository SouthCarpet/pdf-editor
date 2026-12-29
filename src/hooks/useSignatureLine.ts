// Plan 177 A5, controller call 29, and A6, call 17: what the app says about
// the signatures of the document on screen. It stands at the right end of the
// row of the document tabs, so a late answer moves nothing and covers nothing.
import { useRouterState } from "@tanstack/react-router";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import type { SignatureState } from "@/bindings";
import { useSignatureState, type SignedFile } from "@/hooks/useSignatureState";
import { useDocuments } from "@/stores/documentStore";

export interface SignatureLine {
  state: SignatureState;
  /** Two or three words for the row of the tabs. */
  short: string;
  /** What the app found, and where the edits go. */
  sentence: string;
}

/** The short words and the sentence about the signatures of a file. */
export function signatureWords(state: SignatureState, t: TFunction<"workspace">): [string, string] {
  return FOUND[state](t);
}

const FOUND: Record<SignatureState, (t: TFunction<"workspace">) => [string, string]> = {
  unchanged: (t) => [t("signature_line.unchanged_short"), t("signature_line.unchanged")],
  added_after: (t) => [t("signature_line.added_after_short"), t("signature_line.added_after")],
  changed: (t) => [t("signature_line.changed_short"), t("signature_line.changed")],
  cannot_check: (t) => [t("signature_line.cannot_check_short"), t("signature_line.cannot_check")],
};

/** The words about the document on screen. Null when it has no signature. */
export function useSignatureLine(): SignatureLine | null {
  const { t } = useTranslation("workspace");
  const isWorkspace = useRouterState({
    select: (state) => state.location.pathname.startsWith("/workspace/"),
  });
  const activeDocId = useDocuments((state) => state.activeDocId);
  const file = useSignatureState(isWorkspace ? activeDocId : null);
  if (file === null) return null;
  const [short, found] = signatureWords(file.state, t);
  return { state: file.state, short, sentence: `${found} ${whereEditsGo(file, t)}` };
}

function whereEditsGo({ takesEdits }: SignedFile, t: TFunction<"workspace">): string {
  return takesEdits ? t("signature_line.edits_here") : t("signature_line.edits_to_copy");
}
