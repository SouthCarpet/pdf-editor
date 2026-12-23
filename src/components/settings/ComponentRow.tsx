import { useEffect, useRef, type CSSProperties } from "react";
import { CircleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { openWebPage } from "@/tauri/bridge";

interface ComponentRowProps {
  name: string;
  /** The language code. */
  code?: string;
  size?: string;
  state: string;
  /** Where an installed component comes from. */
  source?: string;
  /** The one button of the row; it stays the same element while its text
   * changes, so it keeps the focus. */
  action?: { text: string; label: string; disabled?: boolean; onClick: () => void };
  percent?: number;
  /** Why the install failed, and the official page of the component. */
  failure?: { text: string; hint: string; page: string };
}

/** After an install the button is gone; the focus then goes to the row. */
function useFocusAfterAction(hasAction: boolean) {
  const row = useRef<HTMLLIElement>(null);
  const used = useRef(false);
  useEffect(() => {
    if (hasAction || !used.current) return;
    used.current = false;
    if (document.activeElement === document.body) row.current?.focus();
  }, [hasAction]);
  return { row, markUsed: () => (used.current = true) };
}

function Failure({ text, hint, page }: NonNullable<ComponentRowProps["failure"]>) {
  return (
    <div className="k-alert k-alert--error mt-2">
      <CircleAlert className="k-alert-icon h-4 w-4" aria-hidden="true" />
      <div className="k-alert-body text-pretty break-words">
        <p>{text}</p>
        <p>
          {hint}{" "}
          <button
            type="button"
            className="k-link text-left break-all underline"
            onClick={() => void openWebPage(page)}
          >
            {page}
          </button>
        </p>
      </div>
    </div>
  );
}

function Progress({ name, percent }: { name: string; percent: number }) {
  return (
    <div
      role="progressbar"
      aria-label={name}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent}
      className="k-progress mt-2"
    >
      <span className="k-progress-fill" style={{ "--k-value": percent / 100 } as CSSProperties} />
    </div>
  );
}

/** One component: its name, size, state, source and at most one button. */
export function ComponentRow(props: ComponentRowProps) {
  const { name, code, size, state, source, action, percent, failure } = props;
  const { t } = useTranslation("common");
  const { row, markUsed } = useFocusAfterAction(action !== undefined);
  return (
    <li
      ref={row}
      tabIndex={-1}
      aria-label={name}
      className="border-b border-[var(--color-border)] py-2 text-sm"
    >
      <div className="grid min-h-7 grid-cols-[minmax(0,1.4fr)_4.5rem_minmax(0,1.6fr)_minmax(7rem,auto)] items-center gap-x-4">
        <span className="min-w-0 break-words">
          <span className="font-semibold">{name}</span>{" "}
          {code && <span className="k-caption k-num">{code}</span>}
        </span>{" "}
        <span className="k-caption k-num text-right">{size}</span>{" "}
        <span className="min-w-0">
          {state} {source && <span className="k-caption block">{source}</span>}
        </span>{" "}
        {action && (
          <Button
            variant="outline"
            size="sm"
            className="justify-self-end"
            aria-label={action.label}
            disabled={action.disabled}
            onClick={() => {
              markUsed();
              action.onClick();
            }}
          >
            {action.text}
          </Button>
        )}
      </div>
      {percent !== undefined && (
        <Progress name={t("ocr_languages.progress", { name })} percent={percent} />
      )}
      {failure && <Failure {...failure} />}
    </li>
  );
}
