// The buttons that put a new field on the page, and the keys of the selected
// field that waits for a save.
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import type { OwnFieldKind } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { clampToPage } from "../ownFieldGeometry";
import { isInOpenLayer } from "../shortcuts";
import type { PendingOwnField } from "./formRows";

interface Props {
  docPath: string;
  activePage: number;
  placement: OwnFieldKind | null;
  onPlacementChange: (kind: OwnFieldKind | null) => void;
  selected: PendingOwnField | null;
  pageBox: readonly number[];
}

export function OwnFieldsSection(props: Props) {
  const { activePage, placement, onPlacementChange } = props;
  const { t } = useTranslation("workspace");
  useEscapeEndsPlacement(placement !== null, onPlacementChange);
  useOwnFieldKeys(props);
  // A placement belongs to the page where it started.
  useEffect(() => () => onPlacementChange(null), [activePage, onPlacementChange]);
  return (
    <div className="space-y-2 border-t border-[var(--color-border)] pt-3">
      <h4 className="text-xs font-semibold">{t("forms.own.title")}</h4>
      <div className="flex flex-wrap gap-2">
        <Button
          variant="outline"
          aria-pressed={placement === "text"}
          onClick={() => onPlacementChange("text")}
        >
          {t("forms.own.text")}
        </Button>
        <Button
          variant="outline"
          aria-pressed={placement === "checkbox"}
          onClick={() => onPlacementChange("checkbox")}
        >
          {t("forms.own.checkbox")}
        </Button>
      </div>
      {placement && (
        <p role="status" className="text-xs text-[var(--color-text-muted)]">
          {t("forms.own.place_hint")}
        </p>
      )}
      <p className="text-[11px] leading-relaxed text-[var(--color-text-muted)]">
        {t("forms.own.save_hint")}
      </p>
    </div>
  );
}

/** One Escape closes one thing. An open menu, list or dialog takes the key in
 * the capture phase of `document` and marks it. This listener is one step
 * later, as the one of the search in `useWorkspaceShortcuts`. */
function useEscapeEndsPlacement(isPlacing: boolean, onPlacementChange: Props["onPlacementChange"]) {
  useEffect(() => {
    if (!isPlacing) return;
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      event.stopPropagation();
      onPlacementChange(null);
    }
    const root = document.documentElement;
    root.addEventListener("keydown", onKey, true);
    return () => root.removeEventListener("keydown", onKey, true);
  }, [isPlacing, onPlacementChange]);
}

function useOwnFieldKeys({ docPath, selected, pageBox }: Props) {
  useEffect(() => {
    if (selected === null) return;
    const field = selected;
    function onKey(event: KeyboardEvent) {
      if (event.defaultPrevented || isTyping(event.target) || isInOpenLayer(event.target)) return;
      if (ownFieldKey(event, docPath, field, pageBox)) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [docPath, pageBox, selected]);
}

function isTyping(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.matches("input, textarea, select") || target.isContentEditable)
  );
}

function ownFieldKey(
  event: KeyboardEvent,
  docPath: string,
  field: PendingOwnField,
  pageBox: readonly number[]
): boolean {
  if (event.ctrlKey || event.metaKey || event.altKey) return false;
  if (event.key === "Delete" || event.key === "Backspace") {
    useAnnotations.getState().remove(docPath, field.__clientId);
    return true;
  }
  const delta: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, 1],
    ArrowDown: [0, -1],
  };
  const direction = delta[event.key];
  if (!direction) return false;
  const step = event.shiftKey ? 10 : 1;
  const [x1, y1, x2, y2] = field.rect.map((value) => value ?? 0);
  const [dx, dy] = direction.map((value) => value * step);
  useAnnotations.getState().update(docPath, field.__clientId, {
    rect: clampToPage([x1 + dx, y1 + dy, x2 + dx, y2 + dy], pageBox),
  });
  return true;
}
