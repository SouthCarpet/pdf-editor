// Delta U: reusable Split options panel.
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { missingRangePage, type SplitOptionsValue } from "./defaults";
import { FieldError } from "./fields";

export { DEFAULT_SPLIT_OPTIONS } from "./defaults";
export type { SplitOptionsValue } from "./defaults";

interface Props {
  value: SplitOptionsValue;
  onChange: (next: SplitOptionsValue) => void;
  /** The number of pages of the file, when it is known. */
  total?: number;
}

export function SplitOptions({ value, onChange, total }: Props) {
  const { t } = useTranslation();
  const problemId = useId();
  const ranges = value.ranges;
  const missing = missingRangePage(value, total);
  const describedBy = missing === undefined ? undefined : problemId;
  function setRanges(next: SplitOptionsValue["ranges"]) {
    onChange({ ranges: next });
  }
  return (
    <div className="space-y-2">
      {ranges.map((r, i) => (
        <div key={i} className="flex items-center gap-2">
          <Input
            type="number"
            min={1}
            aria-label={t("split_options.range_start_aria", { index: i + 1 })}
            value={r.from}
            className="w-24"
            aria-describedby={describedBy}
            onChange={(e) =>
              setRanges(
                ranges.map((x, j) => (j === i ? { ...x, from: Number(e.target.value) } : x))
              )
            }
          />
          <span>-</span>
          <Input
            type="number"
            min={1}
            aria-label={t("split_options.range_end_aria", { index: i + 1 })}
            value={r.to}
            className="w-24"
            aria-describedby={describedBy}
            onChange={(e) =>
              setRanges(ranges.map((x, j) => (j === i ? { ...x, to: Number(e.target.value) } : x)))
            }
          />
          <Button
            variant="ghost"
            size="sm"
            onClick={() => setRanges(ranges.filter((_, j) => j !== i))}
            disabled={ranges.length <= 1}
          >
            {t("remove")}
          </Button>
        </div>
      ))}
      {missing !== undefined && (
        <FieldError id={problemId}>{t("tools:pages.missing", { page: missing })}</FieldError>
      )}
      <Button
        variant="outline"
        size="sm"
        onClick={() => setRanges([...ranges, { from: 1, to: 1 }])}
      >
        + {t("tools:split.add_range")}
      </Button>
    </div>
  );
}
