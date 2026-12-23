import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { AlertNote } from "@/components/tools/options/fields";

/** No OCR language is installed: says so and links to Settings, Components. */
export function NoOcrLanguage() {
  const { t } = useTranslation("common");
  return (
    <AlertNote kind="warning">
      {t("ocr_languages.none")}{" "}
      <Link to="/settings" hash="components" className="underline">
        {t("ocr_languages.open_components")}
      </Link>
    </AlertNote>
  );
}
