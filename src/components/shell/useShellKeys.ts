import { useEffect } from "react";
import { shortcutFocus } from "@/components/workspace/shortcuts";
import { commandForEvent } from "@/lib/shortcutRegistry";

/** The help panel and Settings (Kaliber shell core: F1 and Ctrl+comma). */
export function useShellKeys(toggleHelp: () => void, openSettings: () => void): void {
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      const type = commandForEvent(event, shortcutFocus(event.target))?.type;
      if (type !== "open-help" && type !== "open-settings") return;
      event.preventDefault();
      if (type === "open-help") toggleHelp();
      else openSettings();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [toggleHelp, openSettings]);
}
