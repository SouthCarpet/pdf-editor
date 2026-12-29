import { useEffect, useRef, useState } from "react";
import { TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { saveDocument, toastSaveFailure } from "@/lib/documentSave";
import { useHasUnsavedWork } from "@/lib/unsavedWork";
import type { DocId } from "@/stores/documentStore";

interface UnsavedNoteProps {
  docId: DocId;
  /** The name of the file, to tell this button from the ones of other rows. */
  name: string;
  /** Takes the focus when the note goes with its button. */
  onSaved: () => void;
}

/** A tool reads the file on the disk. This line says so when the open document
 * has edits that are not in that file. */
export function UnsavedNote({ docId, name, onSaved }: UnsavedNoteProps) {
  const { t } = useTranslation("common");
  const isUnsaved = useHasUnsavedWork(docId);
  const [isSaving, setSaving] = useState(false);
  const [hasTextDraft, setTextDraft] = useState(false);
  const wasUnsaved = useRef(isUnsaved);

  useEffect(() => {
    const isSavedNow = wasUnsaved.current && !isUnsaved;
    wasUnsaved.current = isUnsaved;
    if (isSavedNow && document.activeElement === document.body) onSaved();
  }, [isUnsaved, onSaved]);

  if (!isUnsaved) return null;

  async function save() {
    if (isSaving) return;
    setSaving(true);
    const result = await saveDocument(docId);
    setSaving(false);
    setTextDraft(result.outcome === "nothing-to-save");
    toastSaveFailure(result, docId);
  }

  return (
    <div className="flex basis-full flex-wrap items-center gap-2 px-2 pb-1 text-sm">
      <TriangleAlert className="h-4 w-4 shrink-0" aria-hidden="true" />
      <span>{t("file_list.unsaved")}</span>
      <Button
        variant="outline"
        size="sm"
        className={isSaving ? "is-disabled" : undefined}
        aria-disabled={isSaving}
        aria-label={t("file_list.save_first_named", { name })}
        onClick={() => void save()}
      >
        {t("file_list.save_first")}
      </Button>
      <span role="status">{hasTextDraft && t("workspace:close_guard.text_draft_hint")}</span>
    </div>
  );
}
