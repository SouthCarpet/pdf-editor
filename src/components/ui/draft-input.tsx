// A text field that keeps what the user types until the text is complete:
// Enter, or the focus leaves the field. So "1" on the way to "12" changes
// nothing, and the field never rewrites the digits under the cursor.
import { useState, type InputHTMLAttributes, type KeyboardEvent } from "react";
import { commandForEvent } from "@/lib/shortcutRegistry";
import { shortcutFocus } from "@/components/workspace/shortcuts";

interface DraftInputProps
  extends Omit<InputHTMLAttributes<HTMLInputElement>, "value" | "onChange" | "onBlur" | "onKeyDown" | "type"> {
  value: string;
  /** Gets the typed text once. When it changes no value, the field shows
   * `value` again. */
  onCommit: (text: string) => void;
}

export function DraftInput({ value, onCommit, ...rest }: DraftInputProps) {
  const [draft, setDraft] = useState<string | null>(null);

  function commit() {
    if (draft === null) return;
    setDraft(null);
    onCommit(draft);
  }

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Tab") {
      // The next control, not the next field of the page. Blur commits.
      event.stopPropagation();
    } else if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      commit();
    } else if (event.key === "Escape") {
      if (draft === null || draft === value) return;
      // One Escape takes back one thing: here the typed text.
      event.preventDefault();
      setDraft(null);
    } else if (commandForEvent(event.nativeEvent, shortcutFocus(event.target)) !== null) {
      // Ctrl+S saves what the field shows.
      commit();
    }
  }

  return (
    <input
      {...rest}
      type="text"
      autoComplete="off"
      spellCheck={false}
      value={draft ?? value}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={commit}
      onKeyDown={onKeyDown}
    />
  );
}
