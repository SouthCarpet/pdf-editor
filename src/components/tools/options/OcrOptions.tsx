// Delta U: reusable OCR options panel. The workspace tools/OcrTool drives
// this with i18n + the languages that list_ocr_backends finds; the
// pipeline node embeds the same component for parity.
import { Input } from "@/components/ui/input";
import { useTranslation } from "react-i18next";
import { NoOcrLanguage } from "@/components/NoOcrLanguage";
import { type OcrEngineId, useOcrBackends } from "@/hooks/useOcrBackends";
import { firstOcrLanguages, installedChoice, missingOcrLanguages } from "@/lib/ocrLanguages";
import { useAppStore } from "@/stores/appStore";
import type { OcrOutputMode } from "@/bindings";
import type { OcrOptionsValue } from "./defaults";
import { AlertNote, SelectField, TextField } from "./fields";

interface Props {
  value: OcrOptionsValue;
  onChange: (next: OcrOptionsValue) => void;
}

/** No language at all, or a stored one that is gone. The value stays as it is. */
function LanguageState({ installed, missing }: { installed?: string[]; missing: string[] }) {
  const { t } = useTranslation("common");
  if (installed?.length === 0) return <NoOcrLanguage />;
  if (missing.length === 0) return null;
  return (
    <AlertNote kind="warning">
      {t("ocr_languages.missing", { languages: missing.join(", ") })}
    </AlertNote>
  );
}

export function OcrOptions({ value, onChange }: Props) {
  const { t, i18n } = useTranslation("common");
  const lastUsed = useAppStore((state) => state.ocrLanguage);
  const setLastUsed = useAppStore((state) => state.setOcrLanguage);
  const backends = useOcrBackends();
  const languagesOf = (engine: OcrEngineId) =>
    backends.find((item) => item.id === engine)?.supported_languages ?? [];
  const backend = backends.find((item) => item.id === value.engine);
  const missing = backend ? missingOcrLanguages(value.language, backend.supported_languages) : [];

  /** The language stays when the other engine has it. */
  const selectEngine = (engine: OcrEngineId) => {
    const installed = languagesOf(engine);
    const keeps = missingOcrLanguages(value.language, installed).length === 0;
    const first = () => firstOcrLanguages(installed, lastUsed, i18n.resolvedLanguage).join("+");
    const language = keeps ? value.language : first() || value.language;
    onChange({ ...value, engine, language });
  };

  /** The next step and OCR of a document start with this choice. */
  const typeLanguage = (language: string) => {
    onChange({ ...value, language });
    const choice = installedChoice(language, backend?.supported_languages ?? []);
    if (choice !== null) setLastUsed(choice);
  };

  return (
    <div className="space-y-4">
      <SelectField
        label={t("ocr_options.engine")}
        value={value.engine}
        onChange={(v) => selectEngine(v as OcrEngineId)}
      >
        <option value="tesseract">{t("ocr_scan.engine_tesseract")}</option>
        <option value="rapidocr">{t("ocr_scan.engine_rapidocr")}</option>
      </SelectField>
      {backend && !backend.available && (
        <AlertNote kind="warning">
          {t("ocr_scan.engine_unavailable", { engine: backend.display_name })}
        </AlertNote>
      )}
      <TextField label={t("ocr_options.language")}>
        <Input
          type="text"
          value={value.language}
          onChange={(e) => typeLanguage(e.target.value)}
          placeholder="eng"
        />
      </TextField>
      <p className="k-caption">
        {t(
          value.engine === "rapidocr"
            ? "ocr_options.language_hint_rapidocr"
            : "ocr_options.language_hint_tesseract"
        )}
      </p>
      <LanguageState installed={backend?.supported_languages} missing={missing} />
      {backend && (
        <p className="k-caption" aria-label={t("ocr_scan.languages")}>
          {backend.supported_languages.map((language) => (
            <code key={language} className="k-num mr-2">
              {language}
            </code>
          ))}
        </p>
      )}
      <TextField label={t("ocr_options.dpi")}>
        <Input
          type="number"
          min={72}
          max={600}
          step={6}
          value={value.dpi}
          onChange={(e) => onChange({ ...value, dpi: Number(e.target.value) })}
        />
      </TextField>
      <SelectField
        label={t("ocr_options.output")}
        value={value.output}
        onChange={(v) => onChange({ ...value, output: v as OcrOutputMode })}
      >
        <option value="searchable_pdf">{t("ocr_options.output_searchable")}</option>
        <option value="pdf_plus_text">{t("ocr_options.output_pdf_text")}</option>
        <option value="text_only">{t("ocr_options.output_text")}</option>
      </SelectField>
    </div>
  );
}
