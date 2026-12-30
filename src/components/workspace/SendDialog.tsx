// Plan 177 A5 part F: "Save to send". The dialog makes the copy when it
// opens, so the list is the one of the finished copy, and a lost letter stops
// the action before the user chooses a name.
import { useState, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import type { FlatCopyStage, FlattenReport } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  DIALOG_WITH_BODY,
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useCertificateChoice, type CertificateChoiceState } from "@/hooks/useCertificateChoice";
import { useFlatCopy } from "@/hooks/useFlatCopy";
import { useFocusWhile } from "@/hooks/useFocusWhile";
import type { FlatCopyState } from "@/lib/flatCopy";
import type { SignOrder } from "@/lib/newCopy";
import { saveErrorText } from "@/lib/saveError";
import { cn } from "@/lib/utils";
import type { DocId } from "@/stores/documentStore";
import { useShowInFolder } from "@/components/opening/useShowInFolder";
import { CertificateChoice } from "./CertificateChoice";
import { Choice, Failure, SignatureWaits } from "./copyDialogParts";
import { flatCopyList, hasNewInPage, hasNotes, type ListLine } from "./flatCopyList";

interface Props {
  open: boolean;
  docId: DocId;
  onOpenChange: (open: boolean) => void;
}

export function SendDialog({ open, docId, onOpenChange }: Props) {
  const { t } = useTranslation(["workspace", "common"]);
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        closeLabel={t("common:close")}
        className={DIALOG_WITH_BODY}
      >
        <DialogHeader className="pr-8">
          <DialogTitle>{t("workspace:send.title")}</DialogTitle>
          <DialogDescription className="text-pretty">
            {t("workspace:send.description")}
          </DialogDescription>
        </DialogHeader>
        <SendCopy docId={docId} onClose={() => onOpenChange(false)} />
      </DialogContent>
    </Dialog>
  );
}

/** Mounted while the dialog is open: its end is the end of the copy. */
function SendCopy({ docId, onClose }: { docId: DocId; onClose: () => void }) {
  const { t } = useTranslation(["workspace", "common"]);
  const showInFolder = useShowInFolder();
  const [withoutNotes, setWithoutNotes] = useState(false);
  const [signatureMayGo, setSignatureMayGo] = useState(false);
  const [signs, setSigns] = useState(false);
  const { state, lastReport, save } = useFlatCopy(docId, withoutNotes, signatureMayGo);
  const choice = useCertificateChoice(signs);
  const isSaved = state.step === "saved";
  const isSigning = state.step === "signing";
  const cancel = useFocusWhile<HTMLButtonElement>(isSigning);
  const canSave = state.step === "ready" && (!signs || choice.order !== null);
  const asksForSignature = state.step === "signed" || signatureMayGo;

  return (
    <>
      <DialogBody>
        {asksForSignature && !isSaved && (
          <div className="grid gap-3">
            <p className="text-pretty text-sm">{t("workspace:send.signed")}</p>
            <Choice checked={signatureMayGo} disabled={isSigning} onChange={setSignatureMayGo}>
              {t("workspace:send.signed_confirm")}
            </Choice>
          </div>
        )}
        <Content state={state} isShort={signs} />
        {lastReport !== null && hasNotes(lastReport) && !isSaved && (
          <Choice checked={withoutNotes} disabled={isSigning} onChange={setWithoutNotes}>
            {t("workspace:send.without_notes")}
          </Choice>
        )}
        {!isSaved && (
          <Choice checked={signs} disabled={isSigning} onChange={setSigns}>
            {t("workspace:send.sign")}
          </Choice>
        )}
        {signs && !isSaved && <CertificateChoice choice={choice} disabled={isSigning} />}
        {isSigning && <SignatureWaits />}
      </DialogBody>
      <DialogFooter>
        <Button ref={cancel} variant="outline" onClick={onClose}>
          {isSaved ? t("common:close") : t("common:cancel")}
        </Button>
        {state.step === "saved" ? (
          <Button onClick={() => void showInFolder([state.path])}>
            {t("common:show_in_folder")}
          </Button>
        ) : (
          <Button disabled={!canSave} onClick={() => save(orderOf(signs, choice))}>
            {t("workspace:send.save")}
          </Button>
        )}
      </DialogFooter>
    </>
  );
}

/** Null for a copy with no signature. The copy itself has no older one. */
function orderOf(signs: boolean, { order }: CertificateChoiceState): SignOrder | null {
  return signs && order !== null ? { ...order, olderMayBreak: false } : null;
}

function Content({ state, isShort }: { state: FlatCopyState; isShort: boolean }) {
  const { t } = useTranslation("workspace");
  switch (state.step) {
    case "signed":
    case "signing":
      return null;
    case "making":
      return <Progress stage={state.stage} />;
    case "failed":
      return <Failure text={saveErrorText(state.error)} result={t("send.not_made")} />;
    case "ready":
      return (
        <>
          <CopyList report={state.report} isShort={isShort} />
          {state.error && (
            <Failure text={saveErrorText(state.error)} result={t("send.not_saved")} />
          )}
        </>
      );
    case "saved":
      return (
        <p role="status" className="text-sm break-words">
          {t("send.saved", { name: state.path.split(/[\\/]/).pop() })}
        </p>
      );
  }
}

const STAGES: Record<FlatCopyStage, { labelKey: string; done: number }> = {
  reading: { labelKey: "send.reading", done: 0 },
  drawing: { labelKey: "send.drawing", done: 1 },
  checking: { labelKey: "send.checking", done: 2 },
};

function Progress({ stage }: { stage: FlatCopyStage }) {
  const { t } = useTranslation("workspace");
  const { labelKey, done } = STAGES[stage];
  const total = Object.keys(STAGES).length;
  return (
    <div role="status" className="space-y-1">
      <p className="k-caption">{t(labelKey)}</p>
      <div
        role="progressbar"
        aria-label={t("send.progress")}
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={done}
        className="k-progress"
      >
        <span className="k-progress-fill" style={{ "--k-value": done / total } as CSSProperties} />
      </div>
    </div>
  );
}

/** Long lists scroll, also with the arrow keys. The short one leaves room for
 * the certificates, so the buttons stay in view. */
function CopyList({ report, isShort }: { report: FlattenReport; isShort: boolean }) {
  const { t } = useTranslation("workspace");
  return (
    <div
      role="region"
      aria-label={t("send.list")}
      tabIndex={0}
      className={cn(
        "grid gap-3 overflow-y-auto text-sm outline-2 outline-offset-2 outline-transparent focus-visible:outline-[var(--color-focus)]",
        isShort ? "max-h-[14vh]" : "max-h-[min(22rem,45vh)]"
      )}
    >
      {!hasNewInPage(report) && <p className="text-pretty">{t("send.nothing")}</p>}
      {flatCopyList(report).map(({ labelKey, lines }) => (
        <section key={labelKey}>
          <h3 className="font-semibold">{t(labelKey)}</h3>
          <ul className="grid gap-1 pt-1">
            {lines.map((line) => (
              <Line key={line.labelKey} {...line} />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

function Line({ labelKey, count, notes = [], names = [] }: ListLine) {
  const { t } = useTranslation("workspace");
  const details = [...notes.map((note) => t("send.note_line", { ...note })), ...names];
  return (
    <li>
      {t(labelKey, { count })}
      {details.length > 0 && (
        <ul className="pl-4 text-[var(--color-text-muted)]">
          {details.map((detail, index) => (
            <li key={index} className="break-words">
              {detail}
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}
