// The options of an export, for the tool page and for the step of the Pipeline.
import type { ExportFormat } from "@/bindings";
import { useTranslation } from "react-i18next";
import { SelectField, SliderField } from "./fields";
import { PagesField } from "./PagesField";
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

interface FieldsProps {
  value: ConvertExportOptionsValue;
  onChange: (next: ConvertExportOptionsValue) => void;
}

const PICTURES: ExportFormat[] = ["png", "jpg", "tiff"];

function PictureFields({ value, onChange }: FieldsProps) {
  const { t } = useTranslation("tools");
  return (
    <>
      <SliderField
        label={t("convert_export.resolution")}
        value={value.dpi}
        min={72}
        max={600}
        unit="dpi"
        onChange={(dpi) => onChange({ ...value, dpi })}
      />
      <SelectField
        label={t("convert_export.colours")}
        value={value.grey ? "grey" : "colour"}
        onChange={(v) => onChange({ ...value, grey: v === "grey" })}
      >
        <option value="colour">{t("convert_export.colours_colour")}</option>
        <option value="grey">{t("convert_export.colours_grey")}</option>
      </SelectField>
      {value.format === "jpg" && (
        <SliderField
          label={t("convert_export.quality")}
          value={value.jpeg_quality}
          min={1}
          max={100}
          onChange={(jpeg_quality) => onChange({ ...value, jpeg_quality })}
        />
      )}
    </>
  );
}

function PdfaField({ value, onChange }: FieldsProps) {
  const { t } = useTranslation("tools");
  return (
    <SelectField
      label={t("convert_export.pdfa_version")}
      value={String(value.pdfa_version)}
      onChange={(v) => onChange({ ...value, pdfa_version: Number(v) })}
    >
      <option value="1">PDF/A-1b</option>
      <option value="2">PDF/A-2b</option>
      <option value="3">PDF/A-3b</option>
    </SelectField>
  );
}

interface Props extends FieldsProps {
  /** The number of pages of the file, when it is known. */
  total?: number;
}

export function ConvertExportOptions({ value, onChange, total }: Props) {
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
      <PagesField
        value={value.pages}
        total={total}
        onChange={(pages) => onChange({ ...value, pages })}
      />
      {PICTURES.includes(value.format) && <PictureFields value={value} onChange={onChange} />}
      {value.format === "pdfa" && <PdfaField value={value} onChange={onChange} />}
    </div>
  );
}
