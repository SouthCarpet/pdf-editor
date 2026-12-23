import { useTranslation } from "react-i18next";

// Counted nouns for the Projects and Pipeline screens. i18next picks the
// plural form of the language (`Intl.PluralRules`); `check-i18n` holds every
// catalog to the forms of its language.
export function useCountLabels() {
  const { t } = useTranslation("common");
  return {
    files: (n: number) => t("projects.files", { count: n }),
    pipelines: (n: number) => t("projects.pipelines", { count: n }),
    projects: (n: number) => t("projects.count", { count: n }),
    steps: (n: number) => t("projects.steps", { count: n }),
  };
}
