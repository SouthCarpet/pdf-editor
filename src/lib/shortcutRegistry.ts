// Plan 177 A3 P3: the user's own keys on top of the one table in
// `shortcuts.ts`. Only changed keys are stored (`appStore.shortcuts`). Each
// key handler asks `commandForEvent`, and each text that names a key asks
// for the rows here.
//
// The choice of the user wins: a default that takes the same key, also one
// that a later version adds, loses that key.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import {
  resolveShortcut,
  rowsConflict,
  SHORTCUT_TABLE,
  type ShortcutAction,
  type ShortcutBinding,
  type ShortcutFocus,
  type ShortcutId,
  type ShortcutKeyEvent,
} from "@/components/workspace/shortcuts";
import { formatKeys } from "@/components/workspace/shortcutDisplay";
import { useAppStore } from "@/stores/appStore";

/** A combination as the user pressed it. `key` is what the keyboard layout
 * gives, `code` the physical key. */
export interface PressedKeys {
  key: string;
  ctrl: boolean;
  shift: boolean;
  code?: string;
  alt?: boolean;
  meta?: boolean;
}

export type RefusalReason = "reserved" | "needs-ctrl";

export type SetKeysResult =
  | { ok: true }
  | { ok: false; conflictWith: ShortcutId }
  | { ok: false; reason: RefusalReason };

type Custom = ReadonlyMap<ShortcutId, PressedKeys>;

const RESERVED_KEY = /^(Escape|Tab|Enter| |F1|ArrowUp|ArrowDown|ArrowLeft|ArrowRight)$/;
/** Select all, copy, paste and cut: every text field uses them with Ctrl. */
const TEXT_FIELD_KEY = /^[acvx]$/i;
const FUNCTION_KEY = /^F([1-9]|1\d|2[0-4])$/;
const NAMED_KEY = /^(F([1-9]|1\d|2[0-4])|PageUp|PageDown|Home|End|Insert|Delete|Backspace)$/;

const rowsOf = (table: readonly ShortcutBinding[], id: ShortcutId) =>
  table.filter((row) => row.id === id);

const CHANGEABLE_IDS: readonly ShortcutId[] = [
  ...new Set(SHORTCUT_TABLE.filter((row) => row.changeable).map((row) => row.id)),
];

export function isChangeable(id: ShortcutId): boolean {
  return CHANGEABLE_IDS.includes(id);
}

/** The first row of a command, with the key of the user in place of its own. */
function customRow(id: ShortcutId, keys: PressedKeys): ShortcutBinding {
  return {
    ...rowsOf(SHORTCUT_TABLE, id)[0],
    keys: [keys.key],
    codes: undefined,
    modifier: keys.ctrl ? "ctrl" : "none",
    ctrlOnly: true,
    shift: keys.shift,
  };
}

/** A key that the user may give to a command: a printable character or a
 * named key that the app does not keep for itself. */
function isReserved({ key, ctrl, shift, alt, meta }: PressedKeys): boolean {
  if (alt || meta || RESERVED_KEY.test(key)) return true;
  if (ctrl && (key === "," || (!shift && TEXT_FIELD_KEY.test(key)))) return true;
  return key.length !== 1 && !NAMED_KEY.test(key);
}

function refusal(id: ShortcutId, keys: PressedKeys): RefusalReason | null {
  if (isReserved(keys)) return "reserved";
  const worksInText = rowsOf(SHORTCUT_TABLE, id)[0].allowInTextInput;
  return worksInText && !keys.ctrl && !FUNCTION_KEY.test(keys.key) ? "needs-ctrl" : null;
}

/** The command that one press of `keys` would also reach, if any. */
function holderOf(id: ShortcutId, keys: PressedKeys, table: readonly ShortcutBinding[]): ShortcutId | null {
  const row = customRow(id, keys);
  return table.find((other) => rowsConflict(row, other, keys.code))?.id ?? null;
}

function isKeys(value: unknown): value is PressedKeys {
  if (typeof value !== "object" || value === null) return false;
  const { key, ctrl, shift } = value as Record<string, unknown>;
  return typeof key === "string" && typeof ctrl === "boolean" && typeof shift === "boolean";
}

/** The stored keys that hold. A damaged row, a reserved key, or a second row
 * of one key is left out, so that row has its default. */
function readCustom(stored: unknown): Custom {
  const values = (typeof stored === "object" && stored !== null ? stored : {}) as Record<string, unknown>;
  const custom = new Map<ShortcutId, PressedKeys>();
  for (const id of CHANGEABLE_IDS) {
    const keys = values[id];
    if (!isKeys(keys) || refusal(id, keys) !== null) continue;
    const earlier = [...custom].map(([other, held]) => customRow(other, held));
    if (holderOf(id, keys, earlier) === null) custom.set(id, keys);
  }
  return custom;
}

/** A default row without the keys that a row of the user holds. */
function withoutTakenKeys(row: ShortcutBinding, taken: readonly ShortcutBinding[]): ShortcutBinding {
  const keys = row.keys.filter(
    (key) => !taken.some((mine) => rowsConflict(mine, { ...row, keys: [key], codes: undefined })),
  );
  if (keys.length === row.keys.length) return row;
  return { ...row, keys, codes: keys.length > 0 ? row.codes : undefined };
}

/** The table as it works now: the user's rows first, then the defaults. */
export function effectiveShortcuts(stored: unknown): readonly ShortcutBinding[] {
  const custom = readCustom(stored);
  const mine = [...custom].map(([id, keys]) => customRow(id, keys));
  const rest = SHORTCUT_TABLE.filter((row) => !custom.has(row.id)).map((row) =>
    withoutTakenKeys(row, mine),
  );
  return [...mine, ...rest];
}

const table = () => effectiveShortcuts(useAppStore.getState().shortcuts);
const custom = () => new Map(readCustom(useAppStore.getState().shortcuts));
const store = (next: Custom) => useAppStore.getState().setShortcuts(Object.fromEntries(next));

export const defaultKeys = (id: ShortcutId) => rowsOf(SHORTCUT_TABLE, id);
export const currentKeys = (id: ShortcutId) => rowsOf(table(), id);
export const isChanged = (id: ShortcutId) => custom().has(id);

/** True when the keys are the one default of the command. */
function isDefault(id: ShortcutId, keys: PressedKeys): boolean {
  const [row, ...others] = defaultKeys(id);
  if (others.length > 0 || row.keys.length !== 1) return false;
  const sameKey = row.keys[0].toLowerCase() === keys.key.toLowerCase();
  return sameKey && (row.modifier === "ctrl") === keys.ctrl && (row.shift ?? false) === keys.shift;
}

export function setKeys(id: ShortcutId, keys: PressedKeys): SetKeysResult {
  const reason = refusal(id, keys);
  if (reason) return { ok: false, reason };
  const holder = holderOf(id, keys, table().filter((row) => row.id !== id));
  if (holder) return { ok: false, conflictWith: holder };
  const next = custom();
  if (isDefault(id, keys)) next.delete(id);
  else {
    const { key, ctrl, shift, code } = keys;
    next.set(id, { key, ctrl, shift, ...(code ? { code } : {}) });
  }
  store(next);
  return { ok: true };
}

/** Gives the command its default keys, unless another command holds one. */
export function reset(id: ShortcutId): SetKeysResult {
  const next = custom();
  next.delete(id);
  const mine = [...next].map(([other, keys]) => customRow(other, keys));
  for (const row of defaultKeys(id)) {
    const holder = mine.find((other) => rowsConflict(other, row));
    if (holder) return { ok: false, conflictWith: holder.id };
  }
  store(next);
  return { ok: true };
}

export function resetAll(): void {
  store(new Map());
}

let recording = false;

/** While the user records a key, no command runs. */
export function setRecording(on: boolean): void {
  recording = on;
}

/** The command of one keydown. Every key handler asks here. */
export function commandForEvent(event: ShortcutKeyEvent, focus: ShortcutFocus): ShortcutAction | null {
  return recording ? null : resolveShortcut(event, focus, table());
}

/** The rows of each command, in the order of the default table. */
export function commandRows(current: readonly ShortcutBinding[]): ShortcutBinding[][] {
  const ids = [...new Set(SHORTCUT_TABLE.map((row) => row.id))];
  return ids.map((id) => rowsOf(current, id));
}

/** The rows that the help lists show: each row with a key, and one row of a
 * command that lost its default key. A tool with no key is not listed. */
export function listedRows(current: readonly ShortcutBinding[]): ShortcutBinding[] {
  return commandRows(current).flatMap((rows) => {
    const bound = rows.filter((row) => row.keys.length > 0);
    if (bound.length > 0) return bound;
    return defaultKeys(rows[0].id)[0].keys.length > 0 ? [rows[0]] : [];
  });
}

/** A pressed combination as text, `Ctrl+Shift+J`. */
export function pressedText(id: ShortcutId, keys: PressedKeys, comma?: string): string {
  return joinKeys([customRow(id, keys)], comma) ?? keys.key;
}

/** The keys of the rows as one short text, `Ctrl+S`; `null` for no key. */
export function joinKeys(rows: readonly ShortcutBinding[], comma = ","): string | null {
  const texts = rows
    .map((row) => formatKeys(row).map((token) => (token === "," ? comma : token)))
    .filter((tokens) => tokens.length > 0)
    .map((tokens) => tokens.map((token) => (token === "/" ? " / " : token)).join(""));
  return texts.length > 0 ? texts.join(" / ") : null;
}

export const keyText = (id: ShortcutId) => joinKeys(currentKeys(id));

export function useShortcutTable(): readonly ShortcutBinding[] {
  const stored = useAppStore((state) => state.shortcuts);
  return useMemo(() => effectiveShortcuts(stored), [stored]);
}

/** The key text of a command in the language of the app. */
export function useKeyText(): (id: ShortcutId) => string | null {
  const { t } = useTranslation("workspace");
  const current = useShortcutTable();
  const comma = t("shortcuts.comma");
  return (id) => joinKeys(rowsOf(current, id), comma);
}
