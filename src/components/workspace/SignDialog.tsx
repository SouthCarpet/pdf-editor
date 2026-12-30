// Plan 177 A5 part C: "Sign with certificate". The dialog has the list of
// certificates, what the user must read before the signature, the wait for
// Windows and the result.
import { useState } from "react";
import { useTranslation } from "react-i18next";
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
import { useCertificateChoice } from "@/hooks/useCertificateChoice";
import { useFocusWhile } from "@/hooks/useFocusWhile";
import { useSignatureState } from "@/hooks/useSignatureState";
import { useSigning } from "@/hooks/useSigning";
import { useHasPendingWork } from "@/lib/saveSnapshot";
import { saveErrorText } from "@/lib/saveError";
import { useDocuments, type DocId } from "@/stores/documentStore";
import { useShowInFolder } from "@/components/opening/useShowInFolder";
import { CertificateChoice } from "./CertificateChoice";
import { Choice, Failure, SignatureWaits } from "./copyDialogParts";

interface Props {
  open: boolean;
  docId: DocId;
  onOpenChange: (open: boolean) => void;
}

export function SignDialog({ open, docId, onOpenChange }: Props) {
  const { t } = useTranslation(["workspace", "common"]);
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        closeLabel={t("common:close")}
        className={DIALOG_WITH_BODY}
      >
        <DialogHeader className="pr-8">
          <DialogTitle>{t("workspace:sign.title")}</DialogTitle>
          <DialogDescription className="text-pretty">
            {t("workspace:sign.description")}
          </DialogDescription>
        </DialogHeader>
        <SignCopy docId={docId} onClose={() => onOpenChange(false)} />
      </DialogContent>
    </Dialog>
  );
}

/** Mounted while the dialog is open: its end cancels the signature. */
function SignCopy({ docId, onClose }: { docId: DocId; onClose: () => void }) {
  const { t } = useTranslation(["workspace", "common"]);
  const { state, sign } = useSigning(docId);
  const choice = useCertificateChoice(true);
  const breaksOlder = useBreaksOlderSignature(docId);
  const [olderMayBreak, setOlderMayBreak] = useState(false);
  const isWaiting = state.step === "waiting";
  const cancel = useFocusWhile<HTMLButtonElement>(isWaiting);

  if (state.step === "signed") return <Signed path={state.path} onClose={onClose} />;

  const { order } = choice;
  const canSign = !isWaiting && order !== null && (!breaksOlder || olderMayBreak);
  const error = state.step === "choosing" ? state.error : undefined;
  return (
    <>
      <DialogBody>
        {breaksOlder && (
          <div className="grid gap-3">
            <p className="text-sm text-pretty">{t("workspace:sign.older")}</p>
            <Choice checked={olderMayBreak} disabled={isWaiting} onChange={setOlderMayBreak}>
              {t("workspace:sign.older_confirm")}
            </Choice>
          </div>
        )}
        <CertificateChoice choice={choice} disabled={isWaiting} />
        {error && <Failure text={saveErrorText(error)} result={t("workspace:sign.not_made")} />}
        {isWaiting && <SignatureWaits />}
      </DialogBody>
      <DialogFooter>
        <Button ref={cancel} variant="outline" onClick={onClose}>
          {t("common:cancel")}
        </Button>
        <Button
          disabled={!canSign}
          onClick={() => order !== null && sign({ ...order, olderMayBreak: breaksOlder })}
        >
          {t("workspace:sign.sign")}
        </Button>
      </DialogFooter>
    </>
  );
}

/** Controller call 38: pending items go into the copy first, and they break a
 * signature that the document has already. After an automatic save they are in
 * the file of the user, where that signature is broken already. */
function useBreaksOlderSignature(docId: DocId): boolean {
  const isSigned = useSignatureState(docId) !== null;
  const isPending = useHasPendingWork(docId);
  const hasTimedSave = useDocuments((s) => s.documents.get(docId)?.timedSave !== undefined);
  return isSigned && (isPending || hasTimedSave);
}

function Signed({ path, onClose }: { path: string; onClose: () => void }) {
  const { t } = useTranslation(["workspace", "common"]);
  const showInFolder = useShowInFolder();
  const close = useFocusWhile<HTMLButtonElement>(true);
  return (
    <>
      <div role="status" className="grid gap-1 text-sm break-words">
        <p>{t("workspace:sign.signed", { name: path.split(/[\\/]/).pop() })}</p>
        <p className="text-pretty">{t("workspace:sign.signed_hint")}</p>
      </div>
      <DialogFooter>
        <Button ref={close} variant="outline" onClick={onClose}>
          {t("common:close")}
        </Button>
        <Button onClick={() => void showInFolder([path])}>
          {t("common:show_in_folder")}
        </Button>
      </DialogFooter>
    </>
  );
}
