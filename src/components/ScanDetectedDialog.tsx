// Phase 13 Task 71 - Auto-prompt scan detection dialog.
//
// When `detect_scanned_pdf` reports a page-text average below the
// threshold, WorkspaceRoute mounts this dialog. The user can pick
// languages, render DPI, and PSM, then trigger an OCR run that
// re-injects an invisible text layer into the open document.
import { useState } from "react";
import { TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { OcrBackendInfo } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { NoOcrLanguage } from "@/components/NoOcrLanguage";
import { AlertNote } from "@/components/tools/options/fields";
import { type OcrEngineId, useOcrBackends } from "@/hooks/useOcrBackends";
import { defaultOcrLanguage } from "@/lib/ocrLanguages";

export type OcrSelections = {
  engine: OcrEngineId;
  languages: string[];
  dpi: number;
  psm: number;
};

interface Props {
  open: boolean;
  onClose: () => void;
  onRunOcr: (selections: OcrSelections) => void;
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
function startingLanguages(available: string[]) {
  const language = defaultOcrLanguage(available);
  return {
    defaultLanguage: language,
    defaults: language === null ? [] : [language],
    withoutEnglish: language !== null && language.toLowerCase() !== "eng",
  };
}

export function ScanDetectedDialog({ open, onClose, onRunOcr }: Props) {
  const { t } = useTranslation("common");
  // Null: the user has selected nothing, so the default language counts.
  const [chosen, setChosen] = useState<string[] | null>(null);
  const [engine, setEngine] = useState<OcrEngineId>("tesseract");
  const [dpi, setDpi] = useState(300);
  const [psm, setPsm] = useState(3);
  const backends = useOcrBackends(open);
  const selectedBackend = backends.find((backend) => backend.id === engine);
  const available = selectedBackend?.supported_languages ?? [];
  const { defaultLanguage, defaults, withoutEnglish } = startingLanguages(available);
  const selected = chosen?.filter((language) => available.includes(language)) ?? defaults;
  const startsWithoutEnglish = chosen === null && withoutEnglish;

  /** The languages that the other engine has stay; with none of them the
   * default counts again. */
  const selectEngine = (nextEngine: OcrEngineId) => {
    setEngine(nextEngine);
    const next = backends.find((backend) => backend.id === nextEngine)?.supported_languages ?? [];
    const kept = selected.filter((language) => next.includes(language));
    setChosen(chosen === null || kept.length === 0 ? null : kept);
  };

  if (!open) return null;

  const toggle = (l: string) => {
    setChosen(selected.includes(l) ? selected.filter((x) => x !== l) : [...selected, l]);
  };

  const run = () => {
    if (selected.length === 0) return;
    onRunOcr({ engine, languages: selected, dpi, psm });
  };

  return (
    <div className="k-modal-root">
      <div className="k-scrim" />
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="ocr-scan-title"
        aria-describedby="ocr-scan-description"
        className="k-dialog max-h-[calc(100vh-2rem)] w-[480px] space-y-3 overflow-y-auto"
      >
        <h2 id="ocr-scan-title" className="k-dialog-title text-balance">
          {t("ocr_scan.title")}
        </h2>
        <p id="ocr-scan-description" className="k-dialog-body text-pretty">
          {t("ocr_scan.description")}
        </p>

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
        {selectedBackend && !selectedBackend.available && (
          <EngineUnavailable backend={selectedBackend} />
        )}

        <div className="k-field-block">
          <p className="k-field-label">{t("ocr_scan.languages")}</p>
          <LanguageToggles available={available} selected={selected} onToggle={toggle} />
          {selectedBackend && available.length === 0 && <NoOcrLanguage />}
          {startsWithoutEnglish && (
            <AlertNote kind="info">
              {t("ocr_languages.default_not_english", { language: defaultLanguage })}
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
            {t("ocr_scan.later")}
          </Button>
          <Button onClick={run} disabled={selected.length === 0}>
            {t("ocr_scan.run")}
          </Button>
        </div>
      </div>
    </div>
  );
}
