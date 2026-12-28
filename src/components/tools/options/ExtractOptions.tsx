// Delta U: reusable Extract options panel.
import type { ExtractOptionsValue } from "./defaults";
import { PageListField } from "./PagesField";
export { DEFAULT_EXTRACT_OPTIONS } from "./defaults";
export type { ExtractOptionsValue } from "./defaults";

interface Props {
  value: ExtractOptionsValue;
  onChange: (next: ExtractOptionsValue) => void;
  /** The number of pages of the file, when it is known. */
  total?: number;
}

export function ExtractOptions({ value, onChange, total }: Props) {
  return (
    <PageListField
      value={value.pageInput}
      total={total}
      onChange={(pageInput) => onChange({ pageInput })}
    />
  );
}
