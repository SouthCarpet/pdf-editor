import { CircleQuestionMark } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { useKeyText } from "@/lib/shortcutRegistry";

/** Help in the top bar of every screen. F1 opens the same panel (`Layout`
 * owns the key). */
export function HelpButton({ onOpen }: { onOpen: () => void }) {
  const { t } = useTranslation("common");
  const key = useKeyText()("open-help") ?? "";
  const name = t("shell.help.title");
  return (
    <Button
      variant="ghost"
      size="icon"
      aria-label={name}
      aria-haspopup="dialog"
      aria-keyshortcuts={key}
      title={`${name} (${key})`}
      onClick={onOpen}
    >
      <CircleQuestionMark className="h-4 w-4" aria-hidden="true" />
    </Button>
  );
}
