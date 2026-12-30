import { CircleAlert } from "lucide-react";

/** Why the flow cannot run, or did not. */
export function RunStop({ text }: { text: string }) {
  return (
    <div className="k-alert k-alert--error">
      <CircleAlert className="k-alert-icon h-4 w-4" aria-hidden="true" />
      <p className="k-alert-body">{text}</p>
    </div>
  );
}
