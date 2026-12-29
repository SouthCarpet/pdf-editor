// Plan 177 A5: the parts that the dialogs "Save to send" and "Sign with
// certificate" share.
import { useEffect, useId, useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/checkbox";

export function Choice({
  checked,
  disabled = false,
  onChange,
  children,
}: {
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex items-center gap-2 text-sm">
      <Checkbox
        id={id}
        checked={checked}
        disabled={disabled}
        onCheckedChange={(next) => onChange(next === true)}
      />
      <label htmlFor={id}>{children}</label>
    </div>
  );
}

/** It comes into view: in a small window the body of the dialog scrolls. */
export function Failure({ text, result }: { text: string; result?: string }) {
  const alert = useRef<HTMLDivElement>(null);
  useEffect(() => {
    alert.current?.scrollIntoView?.({ block: "nearest" });
  }, [text]);
  return (
    <div ref={alert} role="alert" className="k-alert k-alert--error text-sm">
      <span className="k-mark k-mark--error k-alert-icon" aria-hidden="true" />
      <div className="k-alert-body min-w-0 break-words">
        <p>{text}</p>
        {result !== undefined && <p>{result}</p>}
      </div>
    </div>
  );
}

/** Windows or a card can ask for the PIN in a window of its own. The app has
 * no progress of that to show. */
export function SignatureWaits() {
  const { t } = useTranslation("workspace");
  return (
    <p role="status" className="text-sm text-pretty">
      {t("sign.waiting")}
    </p>
  );
}
