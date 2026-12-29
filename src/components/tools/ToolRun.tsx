import { useEffect, useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import type { useToolJob } from "@/hooks/useToolJob";

interface ToolRunProps {
  /** The word on the button, such as "Merge". */
  label: string;
  isReady: boolean;
  job: Pick<ReturnType<typeof useToolJob>, "activeId" | "cancelActive">;
  onRun: () => Promise<void>;
  /** More buttons in the row. */
  children?: ReactNode;
}

/** The button that starts a tool, and "Cancel" while its job runs. */
export function ToolRun({ label, isReady, job, onRun, children }: ToolRunProps) {
  const { t } = useTranslation();
  const isRunning = job.activeId !== null;
  const runButton = useFocusAfter<HTMLButtonElement>(isRunning);
  return (
    <div className="flex items-center gap-2">
      <Button ref={runButton} disabled={!isReady || isRunning} onClick={() => void onRun()}>
        {label}
      </Button>
      {isRunning && (
        <Button variant="outline" onClick={() => void job.cancelActive()}>
          {t("cancel")}
        </Button>
      )}
      {children}
    </div>
  );
}

/** "Cancel" goes when the job ends, and the focus goes with it. This element
 * takes the focus then, but only when nothing else has it. */
function useFocusAfter<T extends HTMLElement>(isRunning: boolean) {
  const target = useRef<T>(null);
  const wasRunning = useRef(isRunning);
  useEffect(() => {
    const hasEnded = wasRunning.current && !isRunning;
    wasRunning.current = isRunning;
    if (hasEnded && document.activeElement === document.body) target.current?.focus();
  }, [isRunning]);
  return target;
}
