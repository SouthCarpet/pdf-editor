// Plan 060 task T1 (R1/R2): pure keyboard-shortcut resolution, kept apart
// from the `window.addEventListener` wiring in `useWorkspaceShortcuts` so
// every combination can be tested as a plain function call - no DOM, no
// React, no jsdom event dispatch.
//
// `SHORTCUT_TABLE` is the one table of keys of the app. The user's own keys
// come on top of it in `lib/shortcutRegistry`; no handler names a key.
//
// Rule: shortcuts are ignored while a text input has focus (typing "+"
// into a field must not zoom the page; Delete/Backspace in a field must
// edit the text), except saves and the field-navigation keys registered
// for the pending-annotation strip.

export type ShortcutAction =
  | { type: "zoom-in" }
  | { type: "zoom-out" }
  | { type: "zoom-reset" }
  | { type: "toggle-book-mode" }
  | { type: "save" }
  | { type: "save-as" }
  | { type: "print" }
  | { type: "undo" }
  | { type: "redo" }
  | { type: "delete-pending" }
  | { type: "next-field" }
  | { type: "previous-field" }
  | { type: "confirm-next-field" }
  | { type: "previous-page" }
  | { type: "next-page" }
  | { type: "previous-spread" }
  | { type: "next-spread" }
  | { type: "first-page" }
  | { type: "last-page" }
  | { type: "open-search" }
  | { type: "close-search" }
  | { type: "next-search-match" }
  | { type: "previous-search-match" }
  | { type: "open-shortcuts" }
  | { type: "open-help" }
  | { type: "open-settings" }
  | { type: "open-file" }
  | { type: "close-tab" }
  | { type: "open-tool"; tool: string }
  | { type: "grid-focus" | "grid-extend" | "grid-move"; direction: GridDirection }
  | { type: "grid-select" }
  | { type: "grid-select-all" }
  | { type: "grid-delete" };

export type GridDirection = "left" | "right" | "up" | "down";

const GRID_DIRECTIONS: Readonly<Record<string, GridDirection>> = {
  ArrowLeft: "left",
  ArrowRight: "right",
  ArrowUp: "up",
  ArrowDown: "down",
};

export type ShortcutGroup = "navigation" | "forms" | "edit" | "organize" | "view" | "file" | "tools";

export type ToolShortcutId =
  | "tool-merge"
  | "tool-split"
  | "tool-edit"
  | "tool-compress"
  | "tool-convert"
  | "tool-crop"
  | "tool-organize"
  | "tool-compare"
  | "tool-unlock"
  | "tool-optimize"
  | "tool-extract";

/** A command of the app. Two rows of one command have one id. */
export type ShortcutId =
  | "open-search"
  | "print"
  | "save-as"
  | "save"
  | "open"
  | "close-tab"
  | "redo"
  | "undo"
  | "zoom-reset"
  | "toggle-book-mode"
  | "zoom-in"
  | "zoom-out"
  | "open-shortcuts"
  | "open-help"
  | "open-settings"
  | "delete-pending"
  | "previous-spread"
  | "next-spread"
  | "previous-page"
  | "next-page"
  | "first-page"
  | "last-page"
  | "close-search"
  | "previous-search-match-f3"
  | "next-search-match-f3"
  | "previous-search-match-enter"
  | "next-search-match-enter"
  | "previous-field"
  | "next-field"
  | "confirm-next-field"
  | "grid-focus"
  | "grid-extend"
  | "grid-move"
  | "grid-select"
  | "grid-select-all"
  | "grid-delete"
  | ToolShortcutId;

/** One row of the workspace shortcut table. T3.3's overlay iterates this
 * list, so a shortcut that is not here cannot appear there. */
export interface ShortcutBinding {
  /** The command of the row. */
  id: ShortcutId;
  action: ShortcutAction["type"];
  /** The tool of an `open-tool` row. */
  tool?: string;
  /** The user may give this command another key. */
  changeable?: boolean;
  keys: readonly string[];
  /** Optional `KeyboardEvent.code` values: numpad Add/Subtract, and the zero
   * and two keys, because a Slovak keyboard gives "é" and "ľ" on them. */
  codes?: readonly string[];
  modifier: "ctrl" | "none" | "any";
  /** The Command (Windows) key does not count as Ctrl. */
  ctrlOnly?: boolean;
  /** When set, Shift must match. When omitted, Shift is ignored (Ctrl+=
   * still zooms in on layouts where "+" needs Shift). */
  shift?: boolean;
  allowInTextInput: boolean;
  /** Enter-based search navigation is only active in the search query. */
  searchInputOnly?: boolean;
  /** Works only in the grid of pages of Organize, and comes first there. */
  pageGridOnly?: boolean;
  /** Catalog key the T3.3 overlay will pass to `t()`. */
  labelKey: string;
  group: ShortcutGroup;
}

type GridRow = Pick<ShortcutBinding, "id" | "action" | "keys" | "labelKey"> &
  Partial<Pick<ShortcutBinding, "modifier" | "shift">>;

const ARROWS = Object.keys(GRID_DIRECTIONS);

const GRID_ROWS: readonly GridRow[] = [
  { id: "grid-focus", action: "grid-focus", keys: ARROWS, labelKey: "shortcuts.grid_focus" },
  { id: "grid-select", action: "grid-select", keys: [" "], labelKey: "shortcuts.grid_select" },
  { id: "grid-extend", action: "grid-extend", keys: ARROWS, shift: true, labelKey: "shortcuts.grid_extend" },
  { id: "grid-select-all", action: "grid-select-all", keys: ["a"], modifier: "ctrl", labelKey: "shortcuts.grid_select_all" },
  { id: "grid-move", action: "grid-move", keys: ARROWS, modifier: "ctrl", labelKey: "shortcuts.grid_move" },
  { id: "grid-delete", action: "grid-delete", keys: ["Delete", "Backspace"], labelKey: "shortcuts.grid_delete" },
];

/** The keys of the grid of pages. */
const GRID_SHORTCUTS = GRID_ROWS.map(
  (row): ShortcutBinding => ({
    modifier: "none",
    shift: false,
    pageGridOnly: true,
    allowInTextInput: false,
    group: "organize",
    ...row,
  }),
);

export const WORKSPACE_SHORTCUTS: readonly ShortcutBinding[] = [
  ...GRID_SHORTCUTS,
  {
    id: "open-search",
    action: "open-search",
    changeable: true,
    keys: ["f"],
    modifier: "ctrl",
    shift: false,
    allowInTextInput: true,
    labelKey: "shortcuts.open_search",
    group: "navigation",
  },
  {
    id: "print",
    action: "print",
    keys: ["p"],
    modifier: "ctrl",
    shift: false,
    allowInTextInput: true,
    labelKey: "print.action",
    group: "file",
  },
  {
    id: "save-as",
    action: "save-as",
    changeable: true,
    keys: ["s"],
    modifier: "ctrl",
    shift: true,
    allowInTextInput: true,
    labelKey: "common:save_as",
    group: "file",
  },
  {
    id: "save",
    action: "save",
    changeable: true,
    keys: ["s"],
    modifier: "ctrl",
    shift: false,
    allowInTextInput: true,
    labelKey: "common:save",
    group: "file",
  },
  {
    id: "redo",
    action: "redo",
    changeable: true,
    keys: ["z"],
    modifier: "ctrl",
    shift: true,
    allowInTextInput: false,
    labelKey: "history.redo",
    group: "edit",
  },
  {
    id: "redo",
    action: "redo",
    changeable: true,
    keys: ["y"],
    modifier: "ctrl",
    shift: false,
    allowInTextInput: false,
    labelKey: "history.redo",
    group: "edit",
  },
  {
    id: "undo",
    action: "undo",
    changeable: true,
    keys: ["z"],
    modifier: "ctrl",
    shift: false,
    allowInTextInput: false,
    labelKey: "history.undo",
    group: "edit",
  },
  {
    id: "zoom-reset",
    action: "zoom-reset",
    keys: ["0"],
    codes: ["Digit0", "Numpad0"],
    modifier: "ctrl",
    allowInTextInput: false,
    labelKey: "toolbar.zoom_reset",
    group: "view",
  },
  {
    id: "toggle-book-mode",
    action: "toggle-book-mode",
    keys: ["2"],
    codes: ["Digit2"],
    modifier: "ctrl",
    shift: false,
    allowInTextInput: false,
    labelKey: "toolbar.book_mode",
    group: "view",
  },
  {
    id: "zoom-in",
    action: "zoom-in",
    changeable: true,
    keys: ["+", "="],
    codes: ["NumpadAdd"],
    modifier: "ctrl",
    allowInTextInput: false,
    labelKey: "zoom_in",
    group: "view",
  },
  {
    id: "zoom-out",
    action: "zoom-out",
    changeable: true,
    keys: ["-"],
    codes: ["NumpadSubtract"],
    modifier: "ctrl",
    allowInTextInput: false,
    labelKey: "zoom_out",
    group: "view",
  },
  {
    id: "open-shortcuts",
    action: "open-shortcuts",
    keys: ["?"],
    modifier: "none",
    shift: true,
    allowInTextInput: false,
    labelKey: "shortcuts.open_shortcuts",
    group: "view",
  },
  {
    id: "open",
    action: "open-file",
    changeable: true,
    keys: ["o"],
    modifier: "ctrl",
    ctrlOnly: true,
    shift: false,
    allowInTextInput: true,
    labelKey: "shortcuts.open_file",
    group: "file",
  },
  {
    id: "close-tab",
    action: "close-tab",
    changeable: true,
    keys: ["w"],
    modifier: "ctrl",
    ctrlOnly: true,
    shift: false,
    allowInTextInput: true,
    labelKey: "shortcuts.close_tab",
    group: "file",
  },
  {
    id: "open-help",
    action: "open-help",
    keys: ["F1"],
    modifier: "any",
    allowInTextInput: true,
    labelKey: "shortcuts.open_help",
    group: "view",
  },
  {
    id: "open-settings",
    action: "open-settings",
    keys: [","],
    modifier: "ctrl",
    ctrlOnly: true,
    allowInTextInput: true,
    labelKey: "shortcuts.open_settings",
    group: "view",
  },
  {
    id: "delete-pending",
    action: "delete-pending",
    keys: ["Delete", "Backspace"],
    modifier: "none",
    allowInTextInput: false,
    labelKey: "pending_annotation.delete",
    group: "edit",
  },
  {
    id: "previous-spread",
    action: "previous-spread",
    keys: ["PageUp"],
    modifier: "ctrl",
    shift: false,
    allowInTextInput: false,
    labelKey: "shortcuts.previous_spread",
    group: "navigation",
  },
  {
    id: "next-spread",
    action: "next-spread",
    keys: ["PageDown"],
    modifier: "ctrl",
    shift: false,
    allowInTextInput: false,
    labelKey: "shortcuts.next_spread",
    group: "navigation",
  },
  {
    id: "previous-page",
    action: "previous-page",
    changeable: true,
    keys: ["PageUp"],
    modifier: "none",
    allowInTextInput: false,
    labelKey: "shortcuts.previous_page",
    group: "navigation",
  },
  {
    id: "next-page",
    action: "next-page",
    changeable: true,
    keys: ["PageDown"],
    modifier: "none",
    allowInTextInput: false,
    labelKey: "shortcuts.next_page",
    group: "navigation",
  },
  {
    id: "first-page",
    action: "first-page",
    keys: ["Home"],
    modifier: "none",
    allowInTextInput: false,
    labelKey: "shortcuts.first_page",
    group: "navigation",
  },
  {
    id: "last-page",
    action: "last-page",
    keys: ["End"],
    modifier: "none",
    allowInTextInput: false,
    labelKey: "shortcuts.last_page",
    group: "navigation",
  },
  {
    id: "close-search",
    action: "close-search",
    keys: ["Escape"],
    modifier: "none",
    allowInTextInput: true,
    labelKey: "shortcuts.close_search",
    group: "navigation",
  },
  {
    id: "previous-search-match-f3",
    action: "previous-search-match",
    keys: ["F3"],
    modifier: "none",
    shift: true,
    allowInTextInput: true,
    labelKey: "shortcuts.previous_search_match",
    group: "navigation",
  },
  {
    id: "next-search-match-f3",
    action: "next-search-match",
    keys: ["F3"],
    modifier: "none",
    shift: false,
    allowInTextInput: true,
    labelKey: "shortcuts.next_search_match",
    group: "navigation",
  },
  {
    id: "previous-search-match-enter",
    action: "previous-search-match",
    keys: ["Enter"],
    modifier: "none",
    shift: true,
    allowInTextInput: true,
    searchInputOnly: true,
    labelKey: "shortcuts.previous_search_match",
    group: "navigation",
  },
  {
    id: "next-search-match-enter",
    action: "next-search-match",
    keys: ["Enter"],
    modifier: "none",
    shift: false,
    allowInTextInput: true,
    searchInputOnly: true,
    labelKey: "shortcuts.next_search_match",
    group: "navigation",
  },
  {
    id: "previous-field",
    action: "previous-field",
    keys: ["Tab"],
    modifier: "none",
    shift: true,
    allowInTextInput: true,
    labelKey: "shortcuts.previous_field",
    group: "forms",
  },
  {
    id: "next-field",
    action: "next-field",
    keys: ["Tab"],
    modifier: "none",
    shift: false,
    allowInTextInput: true,
    labelKey: "shortcuts.next_field",
    group: "forms",
  },
  {
    id: "confirm-next-field",
    action: "confirm-next-field",
    keys: ["Enter"],
    modifier: "none",
    shift: false,
    allowInTextInput: true,
    labelKey: "shortcuts.confirm_next_field",
    group: "forms",
  },
];

function toolRow(tool: string, labelKey: string): ShortcutBinding {
  return {
    id: `tool-${tool}` as ToolShortcutId,
    action: "open-tool",
    tool,
    changeable: true,
    keys: [],
    modifier: "none",
    allowInTextInput: false,
    labelKey,
    group: "tools",
  };
}

/** The tools of Home, in its order. Each has no key until the user gives it one. */
export const TOOL_SHORTCUTS: readonly ShortcutBinding[] = [
  toolRow("edit", "common:tools.edit"),
  toolRow("organize", "common:tools.organize"),
  toolRow("crop", "common:tools.crop"),
  toolRow("compare", "common:tools.compare"),
  toolRow("merge", "common:tools.merge"),
  toolRow("split", "common:tools.split"),
  toolRow("extract", "common:tools.extract"),
  toolRow("compress", "common:tools.compress"),
  toolRow("optimize", "common:tools.optimize"),
  toolRow("convert", "common:tools.convert"),
  toolRow("unlock", "common:tools.unlock"),
];

export const SHORTCUT_TABLE: readonly ShortcutBinding[] = [...WORKSPACE_SHORTCUTS, ...TOOL_SHORTCUTS];

export interface ShortcutFocus {
  isTextInput: boolean;
  /** Tab belongs to the focused element: see `keepsTab`. */
  isFormControl: boolean;
  isStripTextInput: boolean;
  isSearchInput: boolean;
  isPageGrid?: boolean;
  isList?: boolean;
}

/** The subset of `KeyboardEvent` the resolver reads. Kept narrow so tests
 * can pass a plain object instead of constructing a real `KeyboardEvent`. */
export interface ShortcutKeyEvent {
  key: string;
  code?: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  altKey?: boolean;
  isComposing?: boolean;
}

/** A character that an input method or a dead key still composes. */
function isComposed(e: ShortcutKeyEvent): boolean {
  return e.isComposing === true || e.key === "Dead" || e.key === "Process" || e.key === "Unidentified";
}

function modifierMatches(spec: ShortcutBinding, e: ShortcutKeyEvent): boolean {
  if (spec.ctrlOnly && e.metaKey) return false;
  if (spec.modifier === "any") return true;
  return (spec.modifier === "ctrl") === (e.ctrlKey || e.metaKey);
}

function bindingMatches(spec: ShortcutBinding, e: ShortcutKeyEvent): boolean {
  if (!modifierMatches(spec, e)) return false;
  if (spec.shift === true && !e.shiftKey) return false;
  if (spec.shift === false && e.shiftKey) return false;
  const keyHit = spec.keys.some((k) =>
    k.length === 1 ? e.key.toLowerCase() === k.toLowerCase() : e.key === k,
  );
  const codeHit = spec.codes !== undefined && e.code !== undefined && spec.codes.includes(e.code);
  return keyHit || codeHit;
}

/** A row with no Ctrl and a printable key, which a focused list takes as
 * type-ahead. */
function typesText(spec: ShortcutBinding): boolean {
  return spec.modifier === "none" && spec.keys.some((key) => key.length === 1);
}

/** The focus forbids this row, so the key stays with the control. */
function blockedByFocus(spec: ShortcutBinding, context: ShortcutFocus): boolean {
  if (spec.allowInTextInput) return false;
  return context.isTextInput || (context.isList === true && typesText(spec));
}

/** Tab and Enter of the pending strip act only inside the strip. */
function outsideStrip(spec: ShortcutBinding, context: ShortcutFocus): boolean {
  if (context.isStripTextInput) return false;
  if (spec.action === "confirm-next-field") return true;
  return (spec.action === "next-field" || spec.action === "previous-field") && context.isFormControl;
}

/** The row belongs to a place that has no focus now. */
function isElsewhere(spec: ShortcutBinding, context: ShortcutFocus): boolean {
  return (
    (spec.searchInputOnly === true && !context.isSearchInput) ||
    (spec.pageGridOnly === true && context.isPageGrid !== true)
  );
}

function actionOf(spec: ShortcutBinding, e: ShortcutKeyEvent): ShortcutAction {
  if (spec.action === "open-tool") return { type: spec.action, tool: spec.tool ?? "" };
  const direction = spec.pageGridOnly ? GRID_DIRECTIONS[e.key] : undefined;
  return { type: spec.action, ...(direction && { direction }) } as ShortcutAction;
}

/** Resolves one keydown into an action, or `null` if the event is not one of
 * ours. AltGr and Alt combinations and composed characters never are. */
export function resolveShortcut(
  e: ShortcutKeyEvent,
  focus: ShortcutFocus | boolean,
  table: readonly ShortcutBinding[] = SHORTCUT_TABLE,
): ShortcutAction | null {
  if (e.altKey || isComposed(e)) return null;
  const context: ShortcutFocus =
    typeof focus === "boolean"
      ? { isTextInput: focus, isFormControl: focus, isStripTextInput: false, isSearchInput: false }
      : focus;
  for (const spec of table) {
    if (!bindingMatches(spec, e)) continue;
    if (isElsewhere(spec, context)) continue;
    if (blockedByFocus(spec, context) || outsideStrip(spec, context)) return null;
    return actionOf(spec, e);
  }
  return null;
}

/** Enter of the search field and Enter of the pending strip never meet. In the
 * grid of pages a key of the grid wins, so it takes no key from another row. */
function canBeActiveTogether(a: ShortcutBinding, b: ShortcutBinding): boolean {
  const searchAndStrip = (x: ShortcutBinding, y: ShortcutBinding) =>
    x.searchInputOnly === true && y.action === "confirm-next-field";
  const inOnePlace = (a.pageGridOnly ?? false) === (b.pageGridOnly ?? false);
  return inOnePlace && !searchAndStrip(a, b) && !searchAndStrip(b, a);
}

/** One press of a key of `row` would also reach `other`, a row of another
 * command. `code` is the physical key, when the caller knows it. */
export function rowsConflict(row: ShortcutBinding, other: ShortcutBinding, code?: string): boolean {
  if (row.id === other.id || !canBeActiveTogether(row, other)) return false;
  const shifts = row.shift === undefined ? [false, true] : [row.shift];
  return row.keys.some((key) =>
    shifts.some((shiftKey) =>
      bindingMatches(other, { key, code, shiftKey, ctrlKey: row.modifier === "ctrl", metaKey: false }),
    ),
  );
}

/** True when `target` is where typing "+"/"-"/"0"/"s" means literal text,
 * not a shortcut: a text field, a textarea, or a contenteditable region. */
export function isTextInputTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || target.isContentEditable === true;
}

/** An open dialog, popover (Radix gives it the role of a dialog), menu or
 * list. Tab moves inside it, also from its own body. */
const OPEN_LAYER = '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]';

/** True inside an open layer: its keys belong to it, not to the page. */
export function isInOpenLayer(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest(OPEN_LAYER) !== null;
}

/** True when Tab belongs to the element, not to the next field of the page:
 * a native control, an element that Tab itself stops on, or a part of an open
 * layer. */
function keepsTab(target: HTMLElement): boolean {
  return (
    target.tabIndex >= 0 ||
    target.matches("input, textarea, select, button") ||
    target.isContentEditable === true ||
    isInOpenLayer(target)
  );
}

export function shortcutFocus(target: EventTarget | null): ShortcutFocus {
  if (!(target instanceof HTMLElement)) {
    return {
      isTextInput: false,
      isFormControl: false,
      isStripTextInput: false,
      isSearchInput: false,
    };
  }
  const isStripTextInput =
    target instanceof HTMLInputElement &&
    target.type === "text" &&
    target.closest('[data-pending-annotation-host] [role="group"]') !== null;
  return {
    isTextInput: isTextInputTarget(target),
    isFormControl: keepsTab(target),
    isStripTextInput,
    isSearchInput: target.hasAttribute("data-workspace-search-input"),
    isPageGrid: target.hasAttribute("data-page-grid"),
    isList: target.tagName === "SELECT",
  };
}
