import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import type { useToolJob } from "@/hooks/useToolJob";

interface ToolRunProps {
  /** The word on the button, such as "Merge". */
  label: string;
  isReady: boolean;
  job: Pick<ReturnType<typeof useToolJob>, "isRunning">;
  onRun: () => Promise<void>;
  /** More buttons in the row. */
  children?: ReactNode;
}

/** The button that starts a tool. The row of the job has its "Cancel". */
export function ToolRun({ label, isReady, job, onRun, children }: ToolRunProps) {
  return (
    <div className="flex items-center gap-2">
      <Button disabled={!isReady || job.isRunning} onClick={() => void onRun()}>
        {label}
      </Button>
      {children}
    </div>
  );
}
