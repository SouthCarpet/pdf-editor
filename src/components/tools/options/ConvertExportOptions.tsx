// The options of an export, for the tool page and for the step of the Pipeline.
import type { ExportFormat } from "@/bindings";
import { useTranslation } from "react-i18next";
import { SelectField } from "./fields";
import type { ConvertExportOptionsValue } from "./defaults";
export { DEFAULT_CONVERT_EXPORT_OPTIONS } from "./defaults";
export type { ConvertExportOptionsValue } from "./defaults";

const FORMATS: ExportFormat[] = [
  "png",
  "jpg",
  "tiff",
  "txt",
  "html",
  "docx",
  "odt",
  "rtf",
  "epub",
  "pdfa",
];

type TFn = ReturnType<typeof useTranslation>["t"];

function formatLabels(t: TFn): Record<ExportFormat, string> {
  return {
    png: t("convert_export.format_png"),
    jpg: t("convert_export.format_jpg"),
    tiff: t("convert_export.format_tiff"),
    txt: t("convert_export.format_txt"),
    html: t("convert_export.format_html"),
    docx: t("convert_export.format_docx"),
    odt: t("convert_export.format_odt"),
    rtf: t("convert_export.format_rtf"),
    epub: t("convert_export.format_epub"),
    pdfa: t("convert_export.format_pdfa"),
  };
}

interface Props {
  value: ConvertExportOptionsValue;
  onChange: (next: ConvertExportOptionsValue) => void;
}

export function ConvertExportOptions({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  const labels = formatLabels(t);
  return (
    <div className="space-y-4">
      <SelectField
        label={t("convert_export.format")}
        value={value.format}
        onChange={(v) => onChange({ ...value, format: v as ExportFormat })}
      >
        {FORMATS.map((format) => (
          <option key={format} value={format}>
            {labels[format]}
          </option>
        ))}
      </SelectField>
    </div>
  );
}
