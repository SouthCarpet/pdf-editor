// Plan 177 A4, part O: "this page is an image" with the way out of it. The
// Text panel and the OCR panel show this same component.
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { NoOcrLanguage } from "@/components/NoOcrLanguage";
import { Button } from "@/components/ui/button";
import { useDocumentOcr } from "@/hooks/useDocumentOcr";
import { useOcrBackends } from "@/hooks/useOcrBackends";
import { currentLocale } from "@/i18n/format";
import { firstOcrLanguages, ocrLanguageName } from "@/lib/ocrLanguages";
import { useAppStore } from "@/stores/appStore";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";

interface Props {
  docPath: string;
  /** From 0. */
  pageIndex: number;
  /** The panel has another main button now, so this one steps back. */
  secondary?: boolean;
}

/** Values that suit most scans. "More options" can change them. */
const QUICK = { engine: "tesseract", dpi: 300, psm: 3 } as const;

/** The languages to choose from, and the one that is chosen first. */
function useQuickLanguages() {
  const { i18n } = useTranslation();
  const lastUsed = useAppStore((s) => s.ocrLanguage);
  const tesseract = useOcrBackends().find((backend) => backend.id === QUICK.engine);
  const installed = tesseract?.available ? tesseract.supported_languages : [];
  const first = firstOcrLanguages(installed, lastUsed, i18n.resolvedLanguage).join("+");
  return {
    isLoaded: tesseract !== undefined,
    first,
    // The last run can have two languages, for example `slk+eng`.
    choices: installed.includes(first) || first === "" ? installed : [first, ...installed],
  };
}

function languageText(choice: string): string {
  const names = choice.split("+").map((code) => ocrLanguageName(code, currentLocale()));
  return names.join(" + ");
}

export function OcrAction({ docPath, pageIndex, secondary = false }: Props) {
  const { t } = useTranslation("common");
  const openOcrPrompt = useWorkspace((s) => s.openOcrPrompt);
  const { isRunning, run } = useDocumentOcr(docPath);
  // The save of the run closes a text edit that is not applied yet.
  const hasTextDraft = useDocuments((s) => s.documents.get(docPath)?.dirty === true);
  const { isLoaded, first, choices } = useQuickLanguages();
  const [chosen, setChosen] = useState<string | null>(null);
  const language = chosen !== null && choices.includes(chosen) ? chosen : first;
  const hasLanguage = language !== "";
  const blocked = isRunning || hasTextDraft;

  return (
    <section aria-label={t("ocr_action.title")} className="space-y-2">
      <p className="text-xs font-medium">{t("ocr_action.message")}</p>
      {isLoaded && !hasLanguage && <NoOcrLanguage />}
      {hasLanguage && (
        <label className="block space-y-1 text-xs">
          <span>{t("ocr_action.language")}</span>
          <select
            value={language}
            disabled={blocked}
            onChange={(event) => setChosen(event.target.value)}
            className="k-select w-full"
          >
            {choices.map((choice) => (
              <option key={choice} value={choice}>
                {languageText(choice)}
              </option>
            ))}
          </select>
        </label>
      )}
      {hasTextDraft && <p className="k-caption">{t("ocr_action.draft_first")}</p>}
      <div className="flex flex-wrap gap-1">
        <Button
          variant={secondary ? "outline" : "default"}
          disabled={blocked || !hasLanguage}
          onClick={() =>
            run({ ...QUICK, languages: language.split("+"), pages: { page: pageIndex } })
          }
        >
          {t("ocr_action.run_page")}
        </Button>
        <Button variant="outline" disabled={blocked || !hasLanguage} onClick={openOcrPrompt}>
          {t("ocr_action.more")}
        </Button>
      </div>
    </section>
  );
}
