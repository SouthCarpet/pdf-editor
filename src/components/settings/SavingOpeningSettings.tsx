import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { currentLocale } from "@/i18n/format";
import {
  FILE_AUTOSAVE_MINUTES,
  FILE_AUTOSAVE_OFF,
  fileAutosaveMinutes,
} from "@/lib/fileAutosave";
import { DEFAULT_ZOOM_PRESETS, useAppStore } from "@/stores/appStore";
import { pickPaths } from "@/tauri/bridge";
import { SettingSwitch } from "./SettingSwitch";

/** "5 minutes" or "2 hours" in the language of the interface. */
function intervalText(minutes: number): string {
  const [value, unit] = minutes < 60 ? [minutes, "minute"] : [minutes / 60, "hour"];
  return new Intl.NumberFormat(currentLocale(), {
    style: "unit",
    unit,
    unitDisplay: "long",
  }).format(value);
}

function FileAutosaveSetting() {
  const { t } = useTranslation("settings");
  const minutes = useAppStore((s) => fileAutosaveMinutes(s.autosaveToFileIntervalMin));
  const setMinutes = useAppStore((s) => s.setAutosaveToFileIntervalMin);

  return (
    <div className="k-field-block">
      <label className="k-field-label" htmlFor="settings-file-autosave">
        {t("file_autosave")}
      </label>
      <select
        id="settings-file-autosave"
        className="k-select w-full"
        aria-describedby="settings-file-autosave-help"
        value={String(minutes)}
        onChange={(e) => setMinutes(Number(e.target.value))}
      >
        {FILE_AUTOSAVE_MINUTES.map((choice) => (
          <option key={choice} value={String(choice)}>
            {intervalText(choice)}
          </option>
        ))}
        <option value={String(FILE_AUTOSAVE_OFF)}>{t("file_autosave_off")}</option>
      </select>
      <p id="settings-file-autosave-help" className="k-caption">
        {t("file_autosave_help")}
      </p>
    </div>
  );
}

export function SavingOpeningSettings() {
  const { t } = useTranslation("settings");
  const defaultSaveFolder = useAppStore((s) => s.defaultSaveFolder);
  const setDefaultSaveFolder = useAppStore((s) => s.setDefaultSaveFolder);
  const defaultZoom = useAppStore((s) => s.defaultZoom);
  const setDefaultZoom = useAppStore((s) => s.setDefaultZoom);
  const openLastDocumentAtStart = useAppStore((s) => s.openLastDocumentAtStart);
  const setOpenLastDocumentAtStart = useAppStore((s) => s.setOpenLastDocumentAtStart);

  async function pickFolder() {
    const selected = await pickPaths({ directory: true, multiple: false });
    const folder = selected[0];
    if (folder) setDefaultSaveFolder(folder);
  }

  return (
    <section className="k-settings-section" aria-labelledby="saving-opening-heading">
      <h3 id="saving-opening-heading">{t("saving_opening")}</h3>

      <div className="k-field-block">
        <span className="k-field-label">{t("default_save_folder")}</span>
        <p className="truncate text-sm" title={defaultSaveFolder ?? undefined}>
          {defaultSaveFolder ?? t("no_save_folder")}
        </p>
        <div className="mt-1 flex flex-wrap gap-2">
          <Button variant="outline" size="sm" onClick={() => void pickFolder()}>
            {t("pick_folder")}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={defaultSaveFolder === null}
            onClick={() => setDefaultSaveFolder(null)}
          >
            {t("clear_folder")}
          </Button>
        </div>
      </div>

      <FileAutosaveSetting />

      <div className="k-field-block">
        <label className="k-field-label" htmlFor="settings-default-zoom">
          {t("default_zoom")}
        </label>
        <select
          id="settings-default-zoom"
          className="k-select w-full"
          value={String(defaultZoom)}
          onChange={(e) => setDefaultZoom(Number(e.target.value))}
        >
          {DEFAULT_ZOOM_PRESETS.map((z) => (
            <option key={z} value={String(z)}>
              {`${Math.round(z * 100)}%`}
            </option>
          ))}
        </select>
      </div>

      <SettingSwitch checked={openLastDocumentAtStart} onChange={setOpenLastDocumentAtStart}>
        {t("open_last_at_start")}
      </SettingSwitch>
    </section>
  );
}
