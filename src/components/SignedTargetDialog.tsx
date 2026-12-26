// Plan 177 A5, controller call 27: says why the chosen file is not replaced,
// before the tool starts its work.
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useSignedTarget } from "@/stores/signedTargetStore";

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

export function SignedTargetDialog() {
  const { t } = useTranslation("common");
  const pending = useSignedTarget((state) => state.pending);
  if (!pending) return null;

  const { path, answer } = pending;
  return (
    <Dialog open onOpenChange={(isOpen) => !isOpen && answer("cancel")}>
      <DialogContent closeLabel={t("close")}>
        <DialogHeader>
          <DialogTitle>{t("signed_target.title")}</DialogTitle>
          <DialogDescription className="break-words">
            {t("signed_target.body", { name: fileName(path) })}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={() => answer("cancel")}>
            {t("cancel")}
          </Button>
          <Button onClick={() => answer("other-name")}>{t("signed_target.other_name")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
