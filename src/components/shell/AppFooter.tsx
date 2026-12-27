import { useTranslation } from "react-i18next";
import { useSignatureLine } from "@/hooks/useSignatureLine";
import { useKeyText } from "@/lib/shortcutRegistry";

/**
 * The footer of every screen: a short hint line and the Help link at the
 * same place. For a signed document the line about its signature takes the
 * place of the hint. F1 opens the same panel (Layout owns the key).
 */
export function AppFooter({ onOpenHelp }: { onOpenHelp: () => void }) {
  const { t } = useTranslation("common");
  const keyText = useKeyText();
  const signature = useSignatureLine();
  const help = keyText("open-help") ?? "";
  return (
    <footer className="k-footer shrink-0">
      <div className="k-shell py-2">
        <div>
          {/* It is there before its text, so a screen reader says the text. */}
          <span role="status">{signature}</span>
          {signature === null &&
            t("shell.footer_hint", { help, settings: keyText("open-settings") })}
        </div>
        <nav className="k-footer-links" aria-label={t("shell.footer_nav")}>
          <button
            type="button"
            className="k-link"
            aria-haspopup="dialog"
            aria-keyshortcuts={help}
            onClick={onOpenHelp}
          >
            {t("shell.help.link")}
          </button>
        </nav>
      </div>
    </footer>
  );
}
