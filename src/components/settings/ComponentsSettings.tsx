// Settings, section Components (plan 177 A3, P2): the OCR languages of
// Tesseract with Install, the fixed languages of RapidOCR, and LibreOffice.
import { useEffect } from "react";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import type { OcrLanguageRow, OcrLanguageSource } from "@/bindings";
import { formatBytes } from "@/components/tools/optimizeEstimate";
import { AlertNote } from "@/components/tools/options/fields";
import { Button } from "@/components/ui/button";
import { useOcrBackends } from "@/hooks/useOcrBackends";
import { saveErrorText } from "@/lib/saveError";
import {
  useComponentsStore,
  type ComponentsEvent,
  type DownloadFailure,
  type LibreOfficeFailure,
} from "@/stores/componentsStore";
import { pickPaths } from "@/tauri/bridge";
import { ComponentRow } from "./ComponentRow";

const TESSDATA_PAGE = "https://github.com/tesseract-ocr/tessdata_best";
const LIBREOFFICE_PAGE = "https://www.libreoffice.org/download/download-libreoffice/";
const LIBREOFFICE = "LibreOffice";

type SettingsT = TFunction<"settings">;

/** One literal key per value, so the i18n check sees every key. */
const SOURCE_TEXT: Record<OcrLanguageSource, (t: SettingsT) => string> = {
  app: (t) => t("components.source_app"),
  downloaded: (t) => t("components.source_downloaded"),
  user: (t) => t("components.source_user"),
};

const DOWNLOAD_TEXT: Record<DownloadFailure["status"], (t: SettingsT, reason: string) => string> = {
  not_found: (t) => t("components.download.not_found"),
  download_failed: (t, reason) => t("components.download.failed", { reason }),
  wrong_file: (t) => t("components.download.wrong_file"),
  disk_error: (t, detail) =>
    t("components.download.disk_error", {
      reason: saveErrorText({ key: "io_error", data: { detail } }),
    }),
  error: (t, reason) => t("components.download.failed", { reason }),
};

const OFFICE_TEXT: Record<LibreOfficeFailure["status"], (t: SettingsT, reason: string) => string> =
  {
    no_winget: (t) => t("components.office.no_winget"),
    start_failed: (t, reason) => t("components.office.start_failed", { reason }),
    failed: (t, code) => t("components.office.exit_code", { code }),
    error: (t, reason) => t("components.office.start_failed", { reason }),
  };

const EVENT_TEXT: Record<ComponentsEvent["outcome"], (t: SettingsT, name: string) => string> = {
  installed: (t, name) => t("components.event_installed", { name }),
  cancelled: (t, name) => t("components.event_cancelled", { name }),
  failed: (t, name) => t("components.event_failed", { name }),
};

function LanguageRow({ language }: { language: OcrLanguageRow }) {
  const { t } = useTranslation(["settings", "common"]);
  const { code, source } = language;
  const percent = useComponentsStore((state) => state.percents[code]);
  const failure = useComponentsStore((state) => state.failures[code]);
  const install = useComponentsStore((state) => state.installLanguage);
  const cancel = useComponentsStore((state) => state.cancelLanguage);
  const name = language.name ?? code;
  const downloading = percent !== undefined;

  const state = () => {
    if (downloading) return t("components.downloading", { percent });
    return source ? t("components.installed") : t("components.not_installed");
  };
  const action = () => {
    if (downloading) {
      return {
        text: t("common:cancel"),
        label: t("components.cancel_label", { name }),
        onClick: () => cancel(code),
      };
    }
    if (source) return undefined;
    return {
      text: t("components.install"),
      label: t("components.install_label", { name }),
      onClick: () => void install(code),
    };
  };

  return (
    <ComponentRow
      name={name}
      code={language.name ? code : undefined}
      size={formatBytes(language.size)}
      state={state()}
      source={source && !downloading ? SOURCE_TEXT[source](t) : undefined}
      action={action()}
      percent={percent}
      failure={
        failure && {
          text: DOWNLOAD_TEXT[failure.status](t, failure.detail ?? ""),
          hint: t("components.download.page"),
          page: TESSDATA_PAGE,
        }
      }
    />
  );
}

function OcrLanguageList() {
  const { t } = useTranslation(["settings", "common"]);
  const overview = useComponentsStore((state) => state.overview);
  const listError = useComponentsStore((state) => state.listError);
  if (listError) {
    return (
      <p role="alert" className="k-field-error break-words">
        {listError}
      </p>
    );
  }
  if (!overview) return null;
  const { languages, download_error } = overview;
  return (
    <>
      {!languages.some((language) => language.source) && (
        <AlertNote kind="warning">{t("common:ocr_languages.none")}</AlertNote>
      )}
      <ul className="border-t border-[var(--color-border)]">
        {languages.map((language) => (
          <LanguageRow key={language.code} language={language} />
        ))}
      </ul>
      {download_error && (
        <p className="k-field-error break-words">
          {t("components.list_damaged", { reason: download_error })}
        </p>
      )}
    </>
  );
}

function AddLanguageFile() {
  const { t } = useTranslation(["settings", "common"]);
  const adding = useComponentsStore((state) => state.adding);
  const addError = useComponentsStore((state) => state.addError);
  const addLanguage = useComponentsStore((state) => state.addLanguage);

  async function pick() {
    const [path] = await pickPaths({
      multiple: false,
      directory: false,
      filters: [{ name: t("common:file_types.tesseract_data"), extensions: ["traineddata"] }],
    });
    if (path) await addLanguage(path);
  }

  return (
    <div className="space-y-1">
      <Button variant="outline" size="sm" disabled={adding} onClick={() => void pick()}>
        {adding ? t("components.adding_file") : t("components.add_file")}
      </Button>
      <p className="k-caption text-pretty">{t("components.add_file_help")}</p>
      {addError && (
        <p role="alert" className="k-field-error break-words">
          {addError}
        </p>
      )}
    </div>
  );
}

/** The model of RapidOCR has fixed languages; nothing to install. */
function RapidOcrLanguages() {
  const { t } = useTranslation("settings");
  const rapidocr = useOcrBackends().find((backend) => backend.id === "rapidocr");
  if (!rapidocr) return null;
  return (
    <div className="space-y-1">
      <p className="k-field-label">
        {t("ocr_backend_languages", { engine: rapidocr.display_name })}
      </p>
      <p className="k-num text-sm">{rapidocr.supported_languages.join(", ")}</p>
      <p className="k-caption text-pretty">{t("components.rapidocr_help")}</p>
      {!rapidocr.available && rapidocr.unavailable_reason && (
        <AlertNote kind="warning">
          {t("ocr_backend_unavailable", { reason: rapidocr.unavailable_reason })}
        </AlertNote>
      )}
    </div>
  );
}

function LibreOfficeRow() {
  const { t } = useTranslation("settings");
  const installed = useComponentsStore((state) => state.libreOffice);
  const installing = useComponentsStore((state) => state.installingLibreOffice);
  const failure = useComponentsStore((state) => state.libreOfficeFailure);
  const install = useComponentsStore((state) => state.installLibreOffice);
  if (installed === null) return null;

  const state = () => {
    if (installing) return t("components.office.installing");
    return installed ? t("components.installed") : t("components.not_installed");
  };
  return (
    <ul className="border-t border-[var(--color-border)]">
      <ComponentRow
        name={LIBREOFFICE}
        state={state()}
        action={
          installed
            ? undefined
            : {
                text: t("components.install"),
                label: t("components.install_label", { name: LIBREOFFICE }),
                disabled: installing,
                onClick: () => void install(),
              }
        }
        failure={
          failure === null
            ? undefined
            : {
                text: OFFICE_TEXT[failure.status](t, failure.detail ?? ""),
                hint: t("components.office.page"),
                page: LIBREOFFICE_PAGE,
              }
        }
      />
    </ul>
  );
}

/** Says the end of a download or an install to a screen reader. */
function LastEvent() {
  const { t } = useTranslation("settings");
  const event = useComponentsStore((state) => state.lastEvent);
  const languages = useComponentsStore((state) => state.overview?.languages);
  const nameOf = (code: string) =>
    languages?.find((language) => language.code === code)?.name ?? code;
  return (
    <p role="status" className="sr-only">
      {event &&
        EVENT_TEXT[event.outcome](t, event.code === null ? LIBREOFFICE : nameOf(event.code))}
    </p>
  );
}

export function ComponentsSettings() {
  const { t } = useTranslation("settings");
  const load = useComponentsStore((state) => state.load);

  useEffect(() => {
    void load();
  }, [load]);

  return (
    <section id="components" className="k-settings-section" aria-labelledby="components-heading">
      <div>
        <h3 id="components-heading">{t("components.title")}</h3>
        <p className="k-caption text-pretty">{t("components.description")}</p>
      </div>
      <LastEvent />
      <p className="k-field-label">{t("ocr_backend_languages", { engine: "Tesseract" })}</p>
      <OcrLanguageList />
      <AddLanguageFile />
      <RapidOcrLanguages />
      <p className="k-field-label">{t("components.office.title")}</p>
      <LibreOfficeRow />
      <p className="k-caption text-pretty">{t("components.office.help")}</p>
    </section>
  );
}
