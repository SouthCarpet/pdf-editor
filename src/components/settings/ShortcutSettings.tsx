import { useEffect, useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  groupTitle,
  SHORTCUT_GROUP_ORDER,
  shortcutTranslationKey,
} from "@/components/workspace/shortcutDisplay";
import type { ShortcutBinding, ShortcutId } from "@/components/workspace/shortcuts";
import {
  commandRows,
  defaultKeys,
  isChangeable,
  isChanged,
  joinKeys,
  pressedText,
  reset,
  resetAll,
  setKeys,
  setRecording,
  useShortcutTable,
  type SetKeysResult,
} from "@/lib/shortcutRegistry";

/** Keys that only lead to a combination. The recording waits for the rest. */
const WAITING_KEY = /^(Control|Shift|Alt|AltGraph|Meta|CapsLock|NumLock|ScrollLock|Dead|Process|Unidentified)$/;

interface Refusal {
  line: string;
  text: string;
}

/** One line of the list: a command, or two fixed ones with one name. */
interface Line {
  /** The label key, which also names the line. */
  key: string;
  id: ShortcutId;
  rows: ShortcutBinding[];
}

function toLines(table: readonly ShortcutBinding[]): Line[] {
  const lines = new Map<string, Line>();
  for (const rows of commandRows(table)) {
    const key = shortcutTranslationKey(rows[0]);
    const line = lines.get(key);
    if (line) line.rows.push(...rows);
    else lines.set(key, { key, id: rows[0].id, rows: [...rows] });
  }
  return [...lines.values()];
}

export function ShortcutSettings() {
  const { t } = useTranslation(["settings", "workspace", "common"]);
  const table = useShortcutTable();
  const [recording, setRecordingLine] = useState<ShortcutId | null>(null);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [asking, setAsking] = useState(false);
  const lines = toLines(table);
  const comma = t("workspace:shortcuts.comma");
  const nameOf = (id: ShortcutId) => t(shortcutTranslationKey(defaultKeys(id)[0]));

  useEffect(() => {
    setRecording(recording !== null);
    return () => setRecording(false);
  }, [recording]);

  /** Why the keys were not taken, as a sentence; `null` when they were. */
  function refusalText(result: SetKeysResult, keys: (holder: ShortcutId) => string) {
    if (result.ok) return null;
    if ("conflictWith" in result) {
      const holder = result.conflictWith;
      return t("settings:shortcuts.conflict", { key: keys(holder), command: nameOf(holder) });
    }
    return result.reason === "needs-ctrl"
      ? t("settings:shortcuts.needs_ctrl")
      : t("settings:shortcuts.reserved");
  }

  function show(line: Line, text: string | null) {
    setRefusal(text === null ? null : { line: line.key, text });
  }

  function startRecording(line: Line) {
    setRefusal(null);
    setRecordingLine(line.id);
  }

  function onRecordKey(line: Line, event: KeyboardEvent<HTMLButtonElement>) {
    // Tab leaves the field; leaving ends the recording.
    if (recording !== line.id || event.key === "Tab") return;
    event.preventDefault();
    event.stopPropagation();
    if (WAITING_KEY.test(event.key) || event.nativeEvent.isComposing) return;
    setRecordingLine(null);
    if (event.key === "Escape") return;
    const keys = {
      key: event.key,
      code: event.code,
      ctrl: event.ctrlKey,
      shift: event.shiftKey,
      alt: event.altKey || event.getModifierState("AltGraph"),
      meta: event.metaKey,
    };
    show(line, refusalText(setKeys(line.id, keys), () => pressedText(line.id, keys, comma)));
  }

  function resetLine(line: Line) {
    const held = (holder: ShortcutId) =>
      joinKeys(table.filter((row) => row.id === holder), comma) ?? "";
    show(line, refusalText(reset(line.id), held));
  }

  function actions(line: Line, name: string) {
    if (!isChangeable(line.id)) {
      return <span className="k-caption">{t("settings:shortcuts.fixed")}</span>;
    }
    return (
      <>
        {isChanged(line.id) && (
          <Button
            variant="ghost"
            aria-label={t("settings:shortcuts.reset_label", { command: name })}
            onClick={() => resetLine(line)}
          >
            {t("settings:shortcuts.reset")}
          </Button>
        )}
        <Button
          variant="outline"
          aria-label={t("settings:shortcuts.change_label", { command: name })}
          aria-pressed={recording === line.id}
          onClick={(event) => {
            event.currentTarget.focus();
            startRecording(line);
          }}
          onKeyDown={(event) => onRecordKey(line, event)}
          onBlur={() => setRecordingLine((current) => (current === line.id ? null : current))}
        >
          {recording === line.id ? t("settings:shortcuts.press") : t("settings:shortcuts.change")}
        </Button>
      </>
    );
  }

  function row(line: Line) {
    const name = t(shortcutTranslationKey(line.rows[0]));
    const labelId = `shortcut-${line.id}`;
    return (
      <li
        key={line.key}
        aria-labelledby={labelId}
        className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-[var(--color-border)] py-1"
      >
        <span id={labelId} className="min-w-40 flex-1 text-sm">
          {name}
        </span>
        <span
          data-testid="shortcut-keys"
          className="k-num text-sm text-[var(--color-text)]"
        >
          {joinKeys(line.rows, comma) ?? (
            <span className="text-[var(--color-text-muted)]">{t("workspace:shortcuts.no_key")}</span>
          )}
        </span>
        <span className="flex min-h-[var(--control-h)] min-w-44 items-center justify-end gap-2">
          {actions(line, name)}
        </span>
        {recording === line.id && (
          <p role="status" className="k-caption w-full">
            {t("settings:shortcuts.recording")}
          </p>
        )}
        {refusal?.line === line.key && (
          <p role="alert" className="k-field-error w-full">
            {refusal.text}
          </p>
        )}
      </li>
    );
  }

  const changed = lines.some((line) => isChanged(line.id));

  return (
    <section id="shortcuts" className="k-settings-section" aria-labelledby="shortcuts-heading">
      <div>
        <h3 id="shortcuts-heading">{t("settings:shortcuts.title")}</h3>
        <p className="k-caption text-pretty">{t("settings:shortcuts.description")}</p>
      </div>
      {SHORTCUT_GROUP_ORDER.map((group) => (
        <div key={group}>
          <h4 className="k-label">{groupTitle(t, group)}</h4>
          <ul>{lines.filter((line) => line.rows[0].group === group).map(row)}</ul>
        </div>
      ))}
      <Button
        variant="outline"
        className="self-start"
        disabled={!changed}
        onClick={() => setAsking(true)}
      >
        {t("settings:shortcuts.reset_all")}
      </Button>
      <Dialog open={asking} onOpenChange={setAsking}>
        <DialogContent closeLabel={t("common:close")}>
          <DialogHeader>
            <DialogTitle>{t("settings:shortcuts.reset_all_title")}</DialogTitle>
            <DialogDescription>{t("settings:shortcuts.reset_all_body")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setAsking(false)}>
              {t("settings:shortcuts.cancel")}
            </Button>
            <Button
              onClick={() => {
                resetAll();
                setRefusal(null);
                setAsking(false);
              }}
            >
              {t("settings:shortcuts.reset_all")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  );
}
