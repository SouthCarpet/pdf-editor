import { useId, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import type { useToolJob } from "@/hooks/useToolJob";

interface ToolRunProps {
  /** The word on the button, such as "Merge". */
  label: string;
  isReady: boolean;
  /** What the user must do first, when no other place on the page says it. */
  missing?: string;
  job: Pick<ReturnType<typeof useToolJob>, "isRunning">;
  onRun: () => Promise<void>;
  /** More buttons in the row. */
  children?: ReactNode;
}

/** The button that starts a tool. The row of the job has its "Cancel". */
export function ToolRun({ label, isReady, missing, job, onRun, children }: ToolRunProps) {
  const missingId = useId();
  return (
    <div className="flex items-center gap-2">
      <Button
        disabled={!isReady || job.isRunning}
        aria-describedby={missing ? missingId : undefined}
        onClick={() => void onRun()}
      >
        {label}
      </Button>
      {missing && (
        <p id={missingId} className="k-caption">
          {missing}
        </p>
      )}
      {children}
    </div>
  );
}
