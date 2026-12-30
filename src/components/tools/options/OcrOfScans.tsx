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
  const { t, i18n } = useTranslation("tools");
  const lastUsed = useAppStore((state) => state.ocrLanguage);
  const installed = useTesseract()?.supported_languages ?? [];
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
          <Languages value={value} onChange={onChange} />
          <p className="k-caption">{t("optimize.ocr_hint")}</p>
        </SubOptions>
      )}
    </>
  );
}

/** Undefined until the app knows its engines. */
function useTesseract() {
  return useOcrBackends().find((backend) => backend.id === "tesseract");
}

function Languages({ value, onChange }: { value: string; onChange: Props["onChange"] }) {
  const { t } = useTranslation(["tools", "common"]);
  const setLastUsed = useAppStore((state) => state.setOcrLanguage);
  const installed = useTesseract()?.supported_languages;
  if (installed === undefined) return null;
  if (installed.length === 0) return <NoOcrLanguage />;
  const selected = value.split("+").filter(Boolean);
  const missing = missingOcrLanguages(value, installed);

  const select = (languages: string[]) => {
    onChange(languages.join("+"));
    if (languages.length > 0) setLastUsed(languages.join("+"));
  };

  return (
    <>
      <div className="k-field-block">
        <p className="k-label">{t("common:ocr_scan.languages")}</p>
        <OcrLanguageToggles available={installed} selected={selected} onChange={select} />
      </div>
      {selected.length === 0 && (
        <AlertNote kind="warning">{t("optimize.ocr_no_language")}</AlertNote>
      )}
      {missing.length > 0 && (
        <AlertNote kind="warning">
          {t("common:ocr_languages.missing", { languages: missing.join(", ") })}
        </AlertNote>
      )}
    </>
  );
}
