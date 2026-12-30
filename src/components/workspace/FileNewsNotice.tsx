// Plan 177 A6, controller call 33: the file of the tab has a newer version, or
// it is gone. The tab keeps its content until the user decides here.
import { useState } from "react";
import { TriangleAlert } from "lucide-react";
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
import { discardWork } from "@/lib/discardWork";
import { fileOnDisk } from "@/lib/documentFiles";
import { saveDocument, toastSaveFailure } from "@/lib/documentSave";
import { checkFile } from "@/lib/fileNews";
import { fileName } from "@/lib/filePath";
import { useCanSaveAs } from "@/lib/unsavedWork";
import { useDocuments, type DocId } from "@/stores/documentStore";

export function FileNewsNotice({ docId }: { docId: DocId }) {
  const { t } = useTranslation("workspace");
  const news = useDocuments((state) => state.documents.get(docId)?.fileNews);
  const canSaveAs = useCanSaveAs(docId);
  const [isAsking, setAsking] = useState(false);
  const [hasDraft, setDraft] = useState(false);
  if (news === undefined) return null;
  const name = fileName(fileOnDisk(docId));

  async function saveAsNewFile() {
    const result = await saveDocument(docId, { forcePrompt: true });
    setDraft(result.outcome === "nothing-to-save");
    toastSaveFailure(result, docId);
  }

  async function openNewerVersion() {
    setAsking(false);
    await discardWork(docId);
    await checkFile(docId);
  }

  return (
    <div role="alert" className="k-alert k-alert--warning mb-3 shrink-0">
      <TriangleAlert className="k-alert-icon h-4 w-4" aria-hidden="true" />
      <div className="k-alert-body min-w-0 break-words">
        <p>{news === "gone" ? t("file_news.gone", { name }) : t("file_news.changed", { name })}</p>
        {hasDraft && <p>{t("close_guard.text_draft_hint")}</p>}
      </div>
      <div className="flex shrink-0 flex-wrap gap-2">
        {canSaveAs && (
          <Button size="sm" onClick={() => void saveAsNewFile()}>
            {t("file_news.save_new")}
          </Button>
        )}
        {news === "changed" && (
          <Button size="sm" variant="outline" onClick={() => setAsking(true)}>
            {t("file_news.load")}
          </Button>
        )}
      </div>
      <Dialog open={isAsking} onOpenChange={setAsking}>
        <DialogContent closeLabel={t("common:close")}>
          <DialogHeader>
            <DialogTitle>{t("file_news.confirm_title")}</DialogTitle>
            <DialogDescription className="break-words">
              {t("file_news.confirm_body", { name })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => void openNewerVersion()}>
              {t("file_news.confirm")}
            </Button>
            <Button autoFocus onClick={() => setAsking(false)}>
              {t("common:cancel")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
