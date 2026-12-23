// The language control of the header: a list of the available languages by
// their own names, the current one marked.
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { availableLanguages, DEFAULT_LANGUAGE } from "@/lib/languages";
import { useAppStore } from "@/stores/appStore";

export function LanguageMenu() {
  const { t, i18n } = useTranslation("common");
  const setLanguage = useAppStore((s) => s.setLanguage);
  const languages = availableLanguages();
  const current = i18n.resolvedLanguage ?? DEFAULT_LANGUAGE;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="sm" aria-label={t("language")}>
          {current.toUpperCase()}
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuRadioGroup value={current}>
          {languages.map((language) => (
            <DropdownMenuRadioItem
              key={language.code}
              value={language.code}
              lang={language.code}
              onSelect={() => setLanguage(language.code)}
            >
              {language.name}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
