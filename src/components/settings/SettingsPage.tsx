import { useTranslation } from "react-i18next";
import { BuildInfoSettings, UpdatesSettings } from "./BuildInfoSettings";
import { ComponentsSettings } from "./ComponentsSettings";
import { GeneralSettings } from "./GeneralSettings";
import { SavingOpeningSettings } from "./SavingOpeningSettings";
import { ShortcutSettings } from "./ShortcutSettings";

/** Settings: Appearance first, About last (Kaliber shell core). Updates, with
 * the version of the app, comes right after Appearance. */
export function SettingsPage() {
  const { t } = useTranslation("settings");

  return (
    <div className="mx-auto max-w-2xl p-6">
      <div className="k-pagehead">
        <h1 className="k-pagehead-title text-balance">{t("title")}</h1>
      </div>
      <GeneralSettings />
      <UpdatesSettings />
      <SavingOpeningSettings />
      <ComponentsSettings />
      <ShortcutSettings />
      <BuildInfoSettings />
    </div>
  );
}
