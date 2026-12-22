// Plan 177 A2, task 2 (spec 6.3): the X of the "Update available" line and
// the small question it opens. Escape, a click outside and the X itself mean
// "Remind me later", so only the two other choices store anything.
import { useRef, useState } from "react";
import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { toast } from "@/components/ui/toast";
import { useUpdateStore } from "@/stores/updateStore";

const TITLE_ID = "update-notice-question";
const BODY_ID = "update-notice-question-body";

interface UpdateNoticeCloseProps {
  /** Takes the focus after the notice, and this X with it, is gone. */
  moveFocus: () => void;
}

export function UpdateNoticeClose({ moveFocus }: UpdateNoticeCloseProps) {
  const { t } = useTranslation("common");
  const [open, setOpen] = useState(false);
  const later = useRef<HTMLButtonElement>(null);
  // A click outside sets its own focus.
  const clickedOutside = useRef(false);
  const remindLater = useUpdateStore((state) => state.remindLater);
  const skipVersion = useUpdateStore((state) => state.skipVersion);
  const setNoticeHidden = useUpdateStore((state) => state.setNoticeHidden);

  /** The notice hides at once; a choice that was not stored comes back at
   * the next start, so the user learns why. */
  const store = async (choice: Promise<string | null>) => {
    const reason = await choice;
    if (reason === null) return;
    toast({
      variant: "destructive",
      title: t("shell.update_close.not_saved"),
      description: reason,
    });
  };

  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (!next) remindLater();
      }}
    >
      <PopoverTrigger asChild>
        <button type="button" className="k-x-btn" aria-label={t("shell.update_close.button")}>
          <X className="h-3.5 w-3.5" aria-hidden="true" />
        </button>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        aria-labelledby={TITLE_ID}
        aria-describedby={BODY_ID}
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          later.current?.focus();
        }}
        onInteractOutside={() => {
          clickedOutside.current = true;
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          if (!clickedOutside.current) moveFocus();
        }}
      >
        <p id={TITLE_ID} className="k-popover-title">
          {t("shell.update_close.title")}
        </p>
        <p id={BODY_ID} className="k-caption text-pretty">
          {t("shell.update_close.body")}
        </p>
        <div className="mt-3 flex flex-col gap-2">
          <Button ref={later} size="sm" onClick={remindLater}>
            {t("shell.update_close.later")}
          </Button>
          <Button size="sm" variant="outline" onClick={() => void store(skipVersion())}>
            {t("shell.update_close.skip")}
          </Button>
          <Button size="sm" variant="outline" onClick={() => void store(setNoticeHidden(true))}>
            {t("shell.update_close.never")}
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  );
}
