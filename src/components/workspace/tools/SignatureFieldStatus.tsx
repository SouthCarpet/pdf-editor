// What is in a signature field, in words. The app says nothing about who
// signed, and nothing about the worth of the signature.
import { useTranslation } from "react-i18next";
import { CircleAlert, Clock, Info, Signature, TriangleAlert, type LucideIcon } from "lucide-react";
import type { SignatureFieldState, SignatureState } from "@/bindings";
import { signatureWords } from "@/hooks/useSignatureLine";

interface Props {
  state: SignatureFieldState;
  /** What the check found about the whole file. Null while it runs. */
  fileState: SignatureState | null;
}

const SIGNED_ICONS: Record<SignatureState, LucideIcon> = {
  unchanged: Info,
  added_after: Info,
  changed: TriangleAlert,
  cannot_check: CircleAlert,
};

export function SignatureFieldStatus({ state, fileState }: Props) {
  const { t } = useTranslation("workspace");
  if (state === "empty") {
    return <Status icon={Signature} title={t("forms.signature_empty")} />;
  }
  if (state === "time_stamp") {
    return <Status icon={Clock} title={t("forms.time_stamp_note")} />;
  }
  if (fileState === null) return <Status icon={Info} title={t("forms.signature_signed")} />;
  const [, sentence] = signatureWords(fileState, t);
  return (
    <Status icon={SIGNED_ICONS[fileState]} title={t("forms.signature_signed")} text={sentence} />
  );
}

function Status({ icon: Icon, title, text }: { icon: LucideIcon; title: string; text?: string }) {
  return (
    <div className="flex items-start gap-2 text-xs">
      <Icon className="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden="true" />
      <div className="min-w-0">
        <p>{title}</p>
        {text && <p className="text-pretty text-[var(--color-text-muted)]">{text}</p>}
      </div>
    </div>
  );
}
