import { CircleAlert, Info, TriangleAlert, type LucideIcon } from "lucide-react";
import type { SignatureState } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { useSignatureLine, type SignatureLine } from "@/hooks/useSignatureLine";

const TITLE_ID = "signature-mark-title";

const ICONS: Record<SignatureState, LucideIcon> = {
  unchanged: Info,
  added_after: Info,
  changed: TriangleAlert,
  cannot_check: CircleAlert,
};

/** A short text about the signature of the document on screen. A click opens
 * the full sentence, and a screen reader gets it at once. */
export function SignatureMark() {
  const line = useSignatureLine();
  return (
    <div className="flex h-full shrink-0 items-center">
      {/* It is there before its text, so a screen reader says the text. */}
      <span role="status" className="k-sr-only">
        {line?.sentence}
      </span>
      {/* The key: another answer closes the sentence of the one before. */}
      {line && <MarkButton key={line.sentence} {...line} />}
    </div>
  );
}

function MarkButton({ state, short, sentence }: SignatureLine) {
  const Icon = ICONS[state];
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button variant="ghost" size="sm" className="gap-2" aria-label={`${short}. ${sentence}`}>
          <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
          {short}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" collisionPadding={8} aria-labelledby={TITLE_ID}>
        <p id={TITLE_ID} className="k-popover-title">
          {short}
        </p>
        <p className="text-pretty text-sm">{sentence}</p>
      </PopoverContent>
    </Popover>
  );
}
