import { useEffect } from "react";
import { shortcutFocus } from "./shortcuts";

/** Escape clears the selection of a shape on the page. One Escape closes one
 * thing: an open list or dialog and the search take the key before this. */
export function useEscapeDeselects(isSelected: boolean, onDeselect: () => void): void {
  useEffect(() => {
    if (!isSelected) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      if (shortcutFocus(event.target).isTextInput) return;
      event.preventDefault();
      onDeselect();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isSelected, onDeselect]);
}
