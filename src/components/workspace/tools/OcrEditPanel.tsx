import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type OcrSelectableWord } from "@/bindings";
import { Button } from "@/components/ui/button";
import { usePageIsImage } from "@/hooks/usePageIsImage";
import { usePanelDraft } from "@/hooks/usePanelDraft";
import { workingSource } from "@/lib/documentFiles";
import { commitToolOutput } from "@/lib/documentSave";
import { commandErrorDetail } from "@/lib/saveError";
import { useIsOcrRunning } from "@/stores/ocrRunStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { OcrAction } from "../OcrAction";

interface Props {
  docPath: string;
  pageIndex: number;
  words: OcrSelectableWord[];
  selectedIds: Set<number>;
  loading: boolean;
  layerNotice: string | null;
  onClearSelection: () => void;
}

function LoadingWords() {
  const { t } = useTranslation("workspace");
  return <p className="text-xs text-[var(--color-text-muted)]">{t("ocr_edit.loading")}</p>;
}

/** A page with no text layer of this app. A scan gets the way to one. On
 * another page OCR can still read the scanned pages of the document. */
function NoLayer({ docPath, pageIndex }: { docPath: string; pageIndex: number }) {
  const { t } = useTranslation("workspace");
  const pageIsImage = usePageIsImage(docPath, pageIndex);
  const isRunning = useIsOcrRunning(docPath);
  const openOcrPrompt = useWorkspace((s) => s.openOcrPrompt);
  if (pageIsImage === null) return <LoadingWords />;
  if (pageIsImage) return <OcrAction docPath={docPath} pageIndex={pageIndex} />;
  return (
    <div className="space-y-2">
      <p role="status" className="text-xs">
        {t("ocr_edit.no_layer")}
      </p>
      <Button variant="outline" disabled={isRunning} onClick={openOcrPrompt}>
        {t("ocr_edit.other_pages")}
      </Button>
    </div>
  );
}

export function OcrEditPanel({
  docPath,
  pageIndex,
  words,
  selectedIds,
  loading,
  layerNotice,
  onClearSelection,
}: Props) {
  const { t } = useTranslation("workspace");
  const [replacement, setReplacement] = useState("");
  const [saving, setSaving] = useState(false);
  const busy = useIsOcrRunning(docPath) || saving;
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  usePanelDraft(docPath, selectedIds.size > 0 || replacement !== "");

  async function apply(mode: "erase" | "replace") {
    if (selectedIds.size === 0 || (mode === "replace" && replacement.trim() === "")) return;
    setSaving(true);
    setNotice(null);
    setError(null);
    try {
      // Plan 177 A1: the edit starts from the file the tab shows and is
      // saved through the shared tool save path (spec 6.8).
      let skipped = 0;
      const saved = await commitToolOutput(
        docPath,
        docPath,
        ".ocr-edited",
        async (output) => {
          const result = await commands.editOcrPageWordsCmd({
            input: workingSource(docPath),
            output,
            page_index: pageIndex,
            word_ids: [...selectedIds],
            replacement: mode === "replace" ? replacement : null,
          });
          if (result.status === "ok") skipped = result.data.skipped_word_ids.length;
          return result;
        },
      );
      if (saved.outcome === "failed") {
        setError(commandErrorDetail(saved.error));
        return;
      }
      if (saved.outcome !== "saved") return;
      setNotice(
        skipped > 0
          ? t("ocr_edit.saved_patch_only")
          : t(mode === "replace" ? "ocr_edit.saved_replacement" : "ocr_edit.saved_erase")
      );
      onClearSelection();
    } finally {
      setSaving(false);
    }
  }

  return (
    <section aria-labelledby="ocr-edit-title" className="space-y-3">
      <div>
        <h3 id="ocr-edit-title" className="text-sm font-semibold">
          {t("ocr_edit.title")}
        </h3>
        <p className="mt-1 text-[11px] leading-relaxed text-[var(--color-text-muted)]">
          {t("ocr_edit.description")}
        </p>
      </div>

      {loading ? (
        <LoadingWords />
      ) : layerNotice ? (
        <NoLayer docPath={docPath} pageIndex={pageIndex} />
      ) : (
        <>
          <div className="flex items-center justify-between text-xs">
            <span>{t("ocr_edit.word_count", { count: words.length })}</span>
            <span className="font-medium text-[var(--color-accent-soft-foreground)]">
              {t("ocr_edit.selected_count", { count: selectedIds.size })}
            </span>
          </div>
          <p className="text-[11px] leading-relaxed text-[var(--color-text-muted)]">
            {t("ocr_edit.selection_help")}
          </p>
          <Button
            variant="outline"
            className="w-full"
            disabled={busy || selectedIds.size === 0}
            onClick={() => void apply("erase")}
          >
            {saving ? t("ocr_edit.saving") : t("ocr_edit.erase")}
          </Button>
          <label className="block space-y-1 text-xs font-medium">
            <span>{t("ocr_edit.replacement_text")}</span>
            <input
              value={replacement}
              onChange={(event) => setReplacement(event.target.value)}
              className="k-input min-w-0 w-full"
            />
          </label>
          <Button
            className="w-full"
            disabled={busy || selectedIds.size === 0 || replacement.trim() === ""}
            onClick={() => void apply("replace")}
          >
            {saving ? t("ocr_edit.saving") : t("ocr_edit.replace")}
          </Button>
          <p className="text-[10px] leading-relaxed text-[var(--color-text-muted)]">
            {t("ocr_edit.undo_note")}
          </p>
        </>
      )}
      {notice && (
        <p role="status" className="text-xs text-[var(--color-success)]">
          {notice}
        </p>
      )}
      {error && (
        <p role="alert" className="text-xs text-[var(--color-danger)]">
          {error}
        </p>
      )}
    </section>
  );
}
