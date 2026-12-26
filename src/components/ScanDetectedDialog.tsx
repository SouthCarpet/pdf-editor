// "More options" of OCR of the open document (plan 177 A4). It opens only
// from the action of a panel. The user picks the pages, the engine, the
// languages, the DPI and the PSM.
import { useState } from "react";
import { TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { OcrBackendInfo, OcrPages } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Slider } from "@/components/ui/slider";
import { NoOcrLanguage } from "@/components/NoOcrLanguage";
import { AlertNote } from "@/components/tools/options/fields";
import { type OcrEngineId, useOcrBackends } from "@/hooks/useOcrBackends";
import type { OcrRequest } from "@/lib/documentOcr";
import { firstOcrLanguages, missingOcrLanguages } from "@/lib/ocrLanguages";
import { useAppStore } from "@/stores/appStore";

interface Props {
  open: boolean;
  /** The page on screen, from 0. */
  pageIndex: number;
  /** False for a page with text or with an OCR layer: OCR has no use there.
   * Null while the check of the page runs. */
  pageIsImage: boolean | null;
  onClose: () => void;
  onRunOcr: (request: OcrRequest) => void;
}

/** Why the selected engine cannot run. */
function EngineUnavailable({ backend }: { backend: OcrBackendInfo }) {
  const { t } = useTranslation("common");
  return (
    <div role="status" className="k-alert k-alert--warning">
      <TriangleAlert className="k-alert-icon h-4 w-4" aria-hidden="true" />
      <div className="k-alert-body">
        <p>{t("ocr_scan.engine_unavailable", { engine: backend.display_name })}</p>
        {backend.unavailable_reason && (
          <p className="k-caption mt-1 break-words">
            {t("ocr_scan.engine_unavailable_reason", { reason: backend.unavailable_reason })}
          </p>
        )}
      </div>
    </div>
  );
}

interface LanguageTogglesProps {
  available: string[];
  selected: string[];
  onToggle: (language: string) => void;
}

function LanguageToggles({ available, selected, onToggle }: LanguageTogglesProps) {
  return (
    <div className="flex flex-wrap gap-1">
      {available.map((language) => (
        <button
          type="button"
          key={language}
          aria-pressed={selected.includes(language)}
          onClick={() => onToggle(language)}
          className="k-toggle"
        >
          {language}
        </button>
      ))}
    </div>
  );
}

/** The languages that count when the user has selected none yet. */
function useStartingLanguages(available: string[]) {
  const { i18n } = useTranslation();
  const lastUsed = useAppStore((s) => s.ocrLanguage);
  const defaults = firstOcrLanguages(available, lastUsed, i18n.resolvedLanguage);
  const withoutEnglish = defaults.length > 0 && missingOcrLanguages("eng", available).length > 0;
  return { defaults, withoutEnglish };
}

/** The engine and the languages of the run, which depend on each other. */
function useEngineAndLanguages(open: boolean) {
  const [engine, setEngine] = useState<OcrEngineId>("tesseract");
  // Null: the user has selected nothing, so the default language counts.
  const [chosen, setChosen] = useState<string[] | null>(null);
  const backends = useOcrBackends(open);
  const backend = backends.find((candidate) => candidate.id === engine);
  const available = backend?.supported_languages ?? [];
  const { defaults, withoutEnglish } = useStartingLanguages(available);
  const selected = chosen?.filter((language) => available.includes(language)) ?? defaults;

  /** The languages that the other engine has stay; with none of them the
   * default counts again. */
  const selectEngine = (nextEngine: OcrEngineId) => {
    setEngine(nextEngine);
    const next = backends.find((other) => other.id === nextEngine)?.supported_languages ?? [];
    const kept = selected.filter((language) => next.includes(language));
    setChosen(chosen === null || kept.length === 0 ? null : kept);
  };
  const toggle = (l: string) => {
    setChosen(selected.includes(l) ? selected.filter((x) => x !== l) : [...selected, l]);
  };

  return {
    engine,
    backend,
    available,
    selected,
    startsWithoutEnglish: chosen === null && withoutEnglish,
    selectEngine,
    toggle,
  };
}

type PageScope = "page" | "document";

interface PageScopeProps {
  pageNumber: number;
  pageIsImage: boolean | null;
  scope: PageScope;
  onChange: (scope: PageScope) => void;
}

/** This page or the whole document, with what each one reads. */
function PageScopeField({ pageNumber, pageIsImage, scope, onChange }: PageScopeProps) {
  const { t } = useTranslation("common");
  const radio = (value: PageScope, label: string, disabled = false) => (
    <label className="k-radio-row">
      {/* A radio that turns disabled is a new element. The one with the focus
          then leaves the page, and the dialog takes the focus. A radio that
          only turns disabled drops it on the body, where Tab is dead. */}
      <input
        key={String(disabled)}
        type="radio"
        name="ocr-pages"
        className="k-radio-input"
        checked={scope === value}
        disabled={disabled}
        onChange={() => onChange(value)}
      />
      <span className="k-radio-dot" aria-hidden="true" />
      <span className="k-radio-text">{label}</span>
    </label>
  );
  return (
    <fieldset className="k-field-block">
      <legend className="k-field-label">{t("ocr_scan.pages")}</legend>
      {radio("page", t("ocr_scan.pages_this", { page: pageNumber }), pageIsImage === false)}
      {pageIsImage === false && (
        <p className="k-caption">{t("ocr_scan.pages_this_unavailable", { page: pageNumber })}</p>
      )}
      {radio("document", t("ocr_scan.pages_document"))}
      <p className="k-caption">{t("ocr_scan.pages_document_hint")}</p>
    </fieldset>
  );
}

export function ScanDetectedDialog({ open, pageIndex, pageIsImage, onClose, onRunOcr }: Props) {
  const { t } = useTranslation("common");
  // Null: the user has not chosen, so this page counts when it is an image.
  const [chosenScope, setChosenScope] = useState<PageScope | null>(null);
  const scope = pageIsImage === false ? "document" : (chosenScope ?? "page");
  const { engine, backend, available, selected, startsWithoutEnglish, selectEngine, toggle } =
    useEngineAndLanguages(open);
  const [dpi, setDpi] = useState(300);
  const [psm, setPsm] = useState(3);

  const run = () => {
    if (selected.length === 0) return;
    const pages: OcrPages = scope === "page" ? { page: pageIndex } : "image_pages";
    onRunOcr({ engine, languages: selected, dpi, psm, pages });
  };

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent
        closeLabel={t("close")}
        className="max-h-[calc(100vh-2rem)] w-[480px] overflow-y-auto p-4"
      >
        <div className="space-y-3">
          <DialogTitle className="mb-2 text-balance">{t("ocr_scan.title")}</DialogTitle>
          <DialogDescription className="k-dialog-body text-pretty">{t("ocr_scan.description")}</DialogDescription>

          <PageScopeField
            pageNumber={pageIndex + 1}
            pageIsImage={pageIsImage}
            scope={scope}
            onChange={setChosenScope}
          />

          <label className="k-field-block">
            <span className="k-field-label">{t("ocr_scan.engine")}</span>
            <select
              value={engine}
              onChange={(event) => selectEngine(event.target.value as OcrEngineId)}
              className="k-select w-full"
            >
              <option value="tesseract">{t("ocr_scan.engine_tesseract")}</option>
              <option value="rapidocr">{t("ocr_scan.engine_rapidocr")}</option>
            </select>
          </label>
          {backend && !backend.available && <EngineUnavailable backend={backend} />}

          <div className="k-field-block">
            <p className="k-field-label">{t("ocr_scan.languages")}</p>
            <LanguageToggles available={available} selected={selected} onToggle={toggle} />
            {backend && available.length === 0 && <NoOcrLanguage />}
            {startsWithoutEnglish && (
              <AlertNote kind="info">
                {t("ocr_languages.default_not_english", { language: selected.join(" + ") })}
              </AlertNote>
            )}
          </div>

          <div>
            <div className="flex items-center justify-between text-sm">
              <span>{t("ocr_scan.render_dpi")}</span>
              <span className="k-num">{dpi}</span>
            </div>
            <Slider value={[dpi]} min={150} max={600} step={25} onValueChange={(v) => setDpi(v[0])} />
          </div>

          <label className="k-field-block">
            <span className="k-field-label">{t("ocr_scan.psm")}</span>
            <select
              value={psm}
              onChange={(e) => setPsm(Number(e.target.value))}
              disabled={engine === "rapidocr"}
              className="k-select w-full"
            >
              <option value={3}>{t("ocr_scan.psm_auto")}</option>
              <option value={6}>{t("ocr_scan.psm_block")}</option>
              <option value={7}>{t("ocr_scan.psm_line")}</option>
              <option value={11}>{t("ocr_scan.psm_sparse")}</option>
              <option value={12}>{t("ocr_scan.psm_sparse_osd")}</option>
            </select>
          </label>

          <div className="k-dialog-actions pt-2">
            <Button variant="ghost" onClick={onClose}>
              {t("cancel")}
            </Button>
            <Button onClick={run} disabled={selected.length === 0 || pageIsImage === null}>
              {t("ocr_scan.run")}
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
