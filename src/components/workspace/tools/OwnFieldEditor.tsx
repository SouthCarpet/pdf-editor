// The settings of a field of the user that waits for a save. A field that is in
// the file already has only its place here: its name and kind stay.
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { useAnnotations } from "@/stores/annotationsStore";
import type { OwnFieldAnnotation } from "../pendingAnnotationGeometry";
import type { PendingOwnField } from "./formRows";

export function OwnFieldEditor({ docPath, field }: { docPath: string; field: PendingOwnField }) {
  const { t } = useTranslation("workspace");
  const update = (patch: Partial<OwnFieldAnnotation>) =>
    useAnnotations.getState().update(docPath, field.__clientId, patch);
  const id = `own-field-${field.__clientId}`;
  return (
    <div className="space-y-2" data-own-field-editor>
      {field.__replaces === undefined ? <>
        <label htmlFor={id} className="block text-xs">
          {t("forms.own.name")}
        </label>
        <input
          id={id}
          value={field.name}
          onChange={(event) => update({ name: event.target.value })}
          className="k-input min-w-0 w-full"
        />
        <p className="text-xs text-[var(--color-text-muted)]">{t(`forms.kind.${field.kind}`)}</p>
        {field.kind === "text" && (
          <>
            <label className="flex items-center gap-2 text-xs">
              <span className="k-check">
                <input className="k-check-input"
                  type="checkbox"
                  checked={field.multiline}
                  onChange={(event) => update({ multiline: event.target.checked })}
                />
                <svg className="k-check-mark" viewBox="0 0 12 12" aria-hidden="true"><path className="k-check-tick" pathLength="1" d="M2 6 5 9 10 3" /></svg>
              </span>
              {t("forms.own.multiline")}
            </label>
            <label htmlFor={`${id}-size`} className="block text-xs">
              {t("forms.own.font_size")}
            </label>
            <input
              id={`${id}-size`}
              type="number"
              min={0}
              step={1}
              value={field.font_size ?? 0}
              onChange={(event) => {
                const value = event.target.value === "" ? 0 : event.target.valueAsNumber;
                if (Number.isFinite(value) && value >= 0) update({ font_size: value });
              }}
              className="k-input min-w-0 w-full"
            />
          </>
        )}
      </> : null}
      <Button
        variant="outline"
        onClick={(event) => {
          // The row must not select the field that goes away.
          event.stopPropagation();
          const neighbour = titleBeside(event.currentTarget);
          useAnnotations.getState().remove(docPath, field.__clientId);
          neighbour?.focus();
        }}
      >
        {t("forms.own.delete")}
      </Button>
      <p className="text-[11px] text-[var(--color-text-muted)]">{t("forms.own.move_hint")}</p>
    </div>
  );
}

/** The button goes away with its row, so the focus moves to the next row, else
 * to the one before, else to the title of the panel. */
function titleBeside(button: HTMLElement): HTMLElement | null {
  const row = button.closest("li");
  const titles = [row?.nextElementSibling, row?.previousElementSibling].map((other) =>
    other?.querySelector<HTMLElement>("[data-row-title]"),
  );
  return titles.find((title) => title != null) ?? document.getElementById("forms-title");
}
