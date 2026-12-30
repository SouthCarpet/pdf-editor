// The settings of the Stamp step (plan 177 A6, controller call 26). The list
// of the stamps is the one of the workspace. The step holds the id, so a new
// name or a stamp that is gone shows here at once.
import { useTranslation } from "react-i18next";
import type { PageSpot, StampedPages, StampOptions } from "@/bindings";
import { RadioField, SelectField, SliderField } from "@/components/tools/options/fields";
import { SavedPictures } from "@/components/workspace/tools/SavedPictures";
import { RunStop } from "./RunStop";
import { useSignatureStore } from "@/stores/signatureStore";
import { useStampStop } from "./useRunStops";

interface Props {
  options: StampOptions;
  onChange: (options: StampOptions) => void;
}

/** Rust writes a number that is none as null. */
const percent = (share: number | null) => Math.round((share ?? 0) * 100);

export function StampConfig({ options, onChange }: Props) {
  const { t } = useTranslation("pipeline");
  const stop = useStampStop()(options.stamp);
  const error = useSignatureStore((state) => state.error);
  const set = (patch: Partial<StampOptions>) => onChange({ ...options, ...patch });

  return (
    <div className="space-y-4 text-sm">
      {stop && <RunStop text={stop} />}
      {error && (
        <p role="alert" className="text-xs text-pretty text-[var(--color-danger)]">
          {error}
        </p>
      )}
      <SavedPictures
        kind="stamp"
        title={t("workspace:stamp.saved")}
        emptyText={t("stamp.empty")}
        chosenId={options.stamp}
        onChoose={(picture) => set({ stamp: picture.id })}
        // The step then says that its stamp is gone.
        onDeleted={() => {}}
      />
      <SpotField value={options.spot} onChange={(spot) => set({ spot })} />
      <SliderField
        label={t("stamp.width")}
        value={percent(options.width)}
        min={5}
        max={100}
        step={5}
        unit="%"
        onChange={(width) => set({ width: width / 100 })}
      />
      <SliderField
        label={t("workspace:stamp.watermark.opacity")}
        value={percent(options.opacity)}
        min={5}
        max={100}
        step={5}
        unit="%"
        onChange={(opacity) => set({ opacity: opacity / 100 })}
      />
      <SelectField
        label={t("stamp.pages")}
        value={options.pages}
        onChange={(pages) => set({ pages: pages as StampedPages })}
      >
        <option value="all">{t("stamp.pages_all")}</option>
        <option value="first">{t("stamp.pages_first")}</option>
        <option value="last">{t("stamp.pages_last")}</option>
      </SelectField>
    </div>
  );
}

function useSpotNames(): [PageSpot, string][] {
  const { t } = useTranslation("pipeline");
  return [
    ["top_left", t("stamp.spot.top_left")],
    ["top", t("stamp.spot.top")],
    ["top_right", t("stamp.spot.top_right")],
    ["left", t("stamp.spot.left")],
    ["middle", t("stamp.spot.middle")],
    ["right", t("stamp.spot.right")],
    ["bottom_left", t("stamp.spot.bottom_left")],
    ["bottom", t("stamp.spot.bottom")],
    ["bottom_right", t("stamp.spot.bottom_right")],
  ];
}

/** Nine places on a small page, as the user sees the page. */
function SpotField({ value, onChange }: { value: PageSpot; onChange: (spot: PageSpot) => void }) {
  const { t } = useTranslation("pipeline");
  const names = useSpotNames();
  const chosen = names.find(([spot]) => spot === value)?.[1];
  return (
    <fieldset>
      <legend className="k-label mb-1">{t("stamp.place")}</legend>
      <div className="flex items-center gap-3">
        <div className="grid aspect-[3/4] w-28 grid-cols-3 place-items-center rounded-sm border border-[var(--color-border-strong)] bg-[var(--color-surface-raised)] p-1">
          {names.map(([spot, name]) => (
            <span key={spot} title={name}>
              <RadioField
                name="stamp-spot"
                label={<span className="sr-only">{name}</span>}
                checked={spot === value}
                onChange={() => onChange(spot)}
              />
            </span>
          ))}
        </div>
        <span aria-hidden="true">{chosen}</span>
      </div>
    </fieldset>
  );
}
