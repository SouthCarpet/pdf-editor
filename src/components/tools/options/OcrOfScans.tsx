// OCR as a part of Optimize: Tesseract, with the languages of this PC.
import { useTranslation } from "react-i18next";
import { NoOcrLanguage } from "@/components/NoOcrLanguage";
import { OcrLanguageToggles } from "@/components/OcrLanguageToggles";
import { useOcrBackends } from "@/hooks/useOcrBackends";
import { firstOcrLanguages, missingOcrLanguages } from "@/lib/ocrLanguages";
import { useAppStore } from "@/stores/appStore";
import { AlertNote, CheckField, SubOptions } from "./fields";

interface Props {
  /** `slk+eng`, or null for no OCR. Empty: the user has selected no language. */
  value: string | null;
  onChange: (languages: string | null) => void;
}

export function OcrOfScans({ value, onChange }: Props) {
  const { t, i18n } = useTranslation(["tools", "common"]);
  const lastUsed = useAppStore((state) => state.ocrLanguage);
  const tesseract = useOcrBackends().find((backend) => backend.id === "tesseract");
  const installed = tesseract?.supported_languages ?? [];
  const selected = value?.split("+").filter(Boolean) ?? [];
  const missing = tesseract ? missingOcrLanguages(value ?? "", installed) : [];
  const first = () => firstOcrLanguages(installed, lastUsed, i18n.resolvedLanguage).join("+");

  return (
    <>
      <CheckField
        label={t("optimize.ocr")}
        checked={value !== null}
        onChange={(on) => onChange(on ? first() : null)}
      />
      {value !== null && (
        <SubOptions>
          {installed.length > 0 && (
            <div className="k-field-block">
              <p className="k-label">{t("common:ocr_scan.languages")}</p>
              <OcrLanguageToggles
                available={installed}
                selected={selected}
                onChange={(languages) => onChange(languages.join("+"))}
              />
            </div>
          )}
          {tesseract && installed.length === 0 && <NoOcrLanguage />}
          {installed.length > 0 && selected.length === 0 && (
            <AlertNote kind="warning">{t("optimize.ocr_no_language")}</AlertNote>
          )}
          {installed.length > 0 && missing.length > 0 && (
            <AlertNote kind="warning">
              {t("common:ocr_languages.missing", { languages: missing.join(", ") })}
            </AlertNote>
          )}
          <p className="k-caption">{t("optimize.ocr_hint")}</p>
        </SubOptions>
      )}
    </>
  );
}
