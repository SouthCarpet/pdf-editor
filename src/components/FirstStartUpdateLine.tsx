// Plan 177 A2, task 3 (spec 6.3): the one-line question about the update
// check. It shows until the user has answered it, here or in Settings, and no
// automatic check runs before that. The stored setting is the only flag.
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { CheckField } from "@/components/tools/options/fields";
import { Button } from "@/components/ui/button";
import { useUpdateStore } from "@/stores/updateStore";

interface FirstStartUpdateLineProps {
  /** Takes the focus after the line, and its OK button, are gone. */
  moveFocus: () => void;
}

export function FirstStartUpdateLine({ moveFocus }: FirstStartUpdateLineProps) {
  const { t } = useTranslation("common");
  const loaded = useUpdateStore((state) => state.enabled !== null);
  const answered = useUpdateStore((state) => state.answered);
  const saving = useUpdateStore((state) => state.savingConsent);
  const answer = useUpdateStore((state) => state.answerFirstStart);
  const [checked, setChecked] = useState(true);
  const [error, setError] = useState<string | null>(null);

  if (!loaded || answered) return null;
  return (
    <div
      role="group"
      aria-label={t("shell.first_start_update.label")}
      className="k-alert mx-4 mt-2 items-center"
    >
      <div className="k-alert-body">
        <CheckField
          label={t("shell.first_start_update.check")}
          checked={checked}
          onChange={setChecked}
          disabled={saving}
        />
        {error && (
          <p role="alert" className="k-field-error">
            {t("shell.first_start_update.not_saved", { reason: error })}
          </p>
        )}
      </div>
      <Button
        size="sm"
        disabled={saving}
        onClick={() =>
          void answer(checked).then((reason) => {
            setError(reason);
            if (reason === null) moveFocus();
          })
        }
      >
        {t("shell.first_start_update.ok")}
      </Button>
    </div>
  );
}
