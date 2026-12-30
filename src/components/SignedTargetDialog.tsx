// Plan 177 A5, controller call 27: says why the chosen file is not replaced,
// before the tool starts its work. A6, call 33: asks before a save replaces a
// file that is newer than the tab.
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

  const { path, reason, answer } = pending;
  const isNewer = reason === "newer";
  const name = fileName(path);
  return (
    <Dialog open onOpenChange={(isOpen) => !isOpen && answer("cancel")}>
      <DialogContent closeLabel={t("close")}>
        <DialogHeader>
          <DialogTitle>{isNewer ? t("newer_target.title") : t("signed_target.title")}</DialogTitle>
          <DialogDescription className="break-words">
            {isNewer ? t("newer_target.body", { name }) : t("signed_target.body", { name })}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={() => answer("cancel")}>
            {t("cancel")}
          </Button>
          {isNewer && (
            <Button variant="outline" onClick={() => answer("replace")}>
              {t("newer_target.replace")}
            </Button>
          )}
          <Button autoFocus onClick={() => answer("other-name")}>
            {isNewer ? t("newer_target.save_new") : t("signed_target.other_name")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
