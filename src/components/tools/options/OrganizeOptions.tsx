// The settings of the Pipeline steps Rotate, Delete, Reorder and Insert blank.
// They are typed: a step has no page to click on. The Organize panel of a
// document works with the thumbnails instead.
import { useTranslation } from "react-i18next";
import { Input } from "@/components/ui/input";
import { readPageList } from "@/lib/pageList";
import { TextField } from "./fields";
import { PageNumberField, TypedField } from "./TypedField";
import type {
  RotateOptionsValue,
  DeletePagesOptionsValue,
  ReorderOptionsValue,
  InsertBlankOptionsValue,
} from "./defaults";

interface Props<T> {
  value: T;
  onChange: (next: T) => void;
}

/** No document has this page. A wrong text sends it, so the run stops before
 * it changes anything. */
const NO_PAGE = 0;

const partsOf = (text: string) => text.split(",").map((part) => part.trim()).filter(Boolean);

/** The found values, or undefined when one part is wrong. */
function allOf<T>(parts: Array<T | undefined>): T[] | undefined {
  const found = parts.filter((part) => part !== undefined);
  return found.length === parts.length ? found : undefined;
}

/** "1:90": the page and a quarter turn, or more of them. */
function readTurn(part: string): [number, number] | undefined {
  const found = /^([1-9]\d*)\s*:\s*(-?\d+)$/.exec(part);
  if (!found || Number(found[2]) % 90 !== 0) return undefined;
  return [Number(found[1]), Number(found[2])];
}

const readNumber = (part: string) => (/^[1-9]\d*$/.test(part) ? Number(part) : undefined);

export function RotatePagesOptions({ value, onChange }: Props<RotateOptionsValue>) {
  const { t } = useTranslation("tools");
  return (
    <TypedField<RotateOptionsValue["rotations"]>
      label={t("organize.rotate_label")}
      hint={t("organize.rotate_hint")}
      placeholder={t("organize.rotate_placeholder")}
      value={value.rotations}
      write={(rotations) => rotations.map(([page, angle]) => `${page}:${angle}`).join(", ")}
      read={(text) => allOf(partsOf(text).map(readTurn))}
      whenWrong={[[NO_PAGE, 0]]}
      problem={t("organize.rotate_wrong")}
      onChange={(rotations) => onChange({ rotations })}
    />
  );
}

export function DeletePagesOptions({ value, onChange }: Props<DeletePagesOptionsValue>) {
  const { t } = useTranslation("tools");
  return (
    <TypedField
      label={t("organize.delete_label")}
      placeholder={t("organize.delete_placeholder")}
      value={value.pages}
      write={(pages) => pages.join(", ")}
      read={(text) => (partsOf(text).length === 0 ? [] : (readPageList(text).pages ?? undefined))}
      whenWrong={[NO_PAGE]}
      problem={t("pages.wrong")}
      onChange={(pages) => onChange({ pages })}
    />
  );
}

export function ReorderPagesOptions({ value, onChange }: Props<ReorderOptionsValue>) {
  const { t } = useTranslation("tools");
  return (
    <TypedField
      label={t("organize.reorder_label")}
      hint={t("organize.reorder_hint")}
      placeholder={t("organize.reorder_placeholder")}
      value={value.new_order}
      write={(order) => order.join(", ")}
      read={(text) => allOf(partsOf(text).map(readNumber))}
      whenWrong={[NO_PAGE]}
      problem={t("organize.reorder_wrong")}
      onChange={(new_order) => onChange({ new_order })}
    />
  );
}

export function InsertBlankOptions({ value, onChange }: Props<InsertBlankOptionsValue>) {
  const { t } = useTranslation("tools");
  return (
    <div className="space-y-4">
      <PageNumberField
        label={t("organize.after_page")}
        index={value.after_page_index}
        problem={t("pages.wrong_number")}
        onChange={(after_page_index) => onChange({ ...value, after_page_index })}
      />
      <TextField label={t("organize.width_pt")}>
        <Input
          type="number"
          min={1}
          value={value.width}
          onChange={(e) => onChange({ ...value, width: Number(e.target.value) })}
        />
      </TextField>
      <TextField label={t("organize.height_pt")}>
        <Input
          type="number"
          min={1}
          value={value.height}
          onChange={(e) => onChange({ ...value, height: Number(e.target.value) })}
        />
      </TextField>
    </div>
  );
}
