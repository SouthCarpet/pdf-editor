// Plan 177 A3 P3: the one table of shortcuts, through its public functions.
// Oracle: sub-plan A3 "P3: Shortcuts and version" (changeable set, reserved
// keys, conflicts, stored values) and spec 6.4.
import { beforeEach, describe, expect, it } from "vitest";
import {
  commandForEvent,
  currentKeys,
  defaultKeys,
  isChangeable,
  keyText,
  reset,
  resetAll,
  setKeys,
  setRecording,
} from "../shortcutRegistry";
import {
  resolveShortcut,
  rowsConflict,
  shortcutFocus,
  SHORTCUT_TABLE,
  TOOL_SHORTCUTS,
  type ShortcutKeyEvent,
} from "@/components/workspace/shortcuts";
import { TOOLS } from "@/config/tools";
import { useAppStore } from "@/stores/appStore";

function press(key: string, extra: Partial<ShortcutKeyEvent> = {}): ShortcutKeyEvent {
  return { key, ctrlKey: false, metaKey: false, shiftKey: false, ...extra };
}
const ctrl = (key: string, extra: Partial<ShortcutKeyEvent> = {}) =>
  press(key, { ctrlKey: true, ...extra });
const page = shortcutFocus(null);
const textField = { isTextInput: true, isFormControl: true, isStripTextInput: false, isSearchInput: false };
const run = (event: ShortcutKeyEvent, focus = page) => commandForEvent(event, focus)?.type ?? null;
const store = (shortcuts: Record<string, unknown>) => useAppStore.setState({ shortcuts });
const stored = () => useAppStore.getState().shortcuts;

beforeEach(() => {
  localStorage.clear();
  setRecording(false);
  store({});
});

describe("the table", () => {
  it("open is Ctrl+O and close tab is Ctrl+W, also from a text field", () => {
    expect(run(ctrl("o"), textField)).toBe("open-file");
    expect(run(ctrl("w"), textField)).toBe("close-tab");
  });

  it("holds F1, Ctrl+comma and the print key", () => {
    expect(run(press("F1"))).toBe("open-help");
    expect(run(ctrl(","))).toBe("open-settings");
    expect(run(ctrl("p"))).toBe("print");
  });

  it("has one command with no key for each tool of Home", () => {
    const tools = TOOLS.map((tool) => tool.id);
    expect(TOOL_SHORTCUTS.map((row) => row.tool)).toEqual(tools);
    expect(TOOL_SHORTCUTS.flatMap((row) => row.keys)).toEqual([]);
  });

  it("lets the user change only the listed commands", () => {
    const changeable = [...new Set(SHORTCUT_TABLE.map((row) => row.id))].filter(isChangeable);
    expect(new Set(changeable)).toEqual(
      new Set([
        "open",
        "save",
        "save-as",
        "close-tab",
        "undo",
        "redo",
        "zoom-in",
        "zoom-out",
        "next-page",
        "previous-page",
        "open-search",
        ...TOOL_SHORTCUTS.map((row) => row.id),
      ]),
    );
  });

  it("keeps Ctrl+0, Ctrl+plus and Ctrl+minus on a Slovak keyboard and the number block", () => {
    // The zero key of the main row gives "é" on a Slovak keyboard.
    expect(run(ctrl("é", { code: "Digit0" }))).toBe("zoom-reset");
    expect(run(ctrl("0", { code: "Numpad0" }))).toBe("zoom-reset");
    expect(run(ctrl("+", { code: "Digit1" }))).toBe("zoom-in");
    expect(run(ctrl("+", { code: "NumpadAdd" }))).toBe("zoom-in");
    expect(run(ctrl("-", { code: "Slash" }))).toBe("zoom-out");
    expect(run(ctrl("-", { code: "NumpadSubtract" }))).toBe("zoom-out");
  });

  // Plan 177 A3 P4, gap (b) of P3: the main row of a Slovak keyboard gives
  // "ľ" on the key of 2.
  it("keeps Ctrl+2 on a Slovak keyboard and on the English one", () => {
    expect(run(ctrl("ľ", { code: "Digit2" }))).toBe("toggle-book-mode");
    expect(run(ctrl("2", { code: "Digit2" }))).toBe("toggle-book-mode");
    expect(run(ctrl("ľ", { code: "Digit3" }))).toBeNull();
  });

  it.each([
    ["AltGr", ctrl("s", { altKey: true })],
    ["an input method composition", ctrl("s", { isComposing: true })],
    ["a dead key", ctrl("Dead", { code: "Digit0" })],
  ])("takes %s as no shortcut", (_name, event) => {
    expect(run(event)).toBeNull();
  });

  it("resolves with the table that it gets", () => {
    const table = SHORTCUT_TABLE.filter((row) => row.id !== "save");
    expect(resolveShortcut(ctrl("s"), false, table)).toBeNull();
    expect(resolveShortcut(ctrl("s"), false)).toEqual({ type: "save" });
  });
});

describe("the grid of pages of Organize", () => {
  const grid = { ...page, isPageGrid: true };

  it("has its own meaning for the arrows, Space, Ctrl+A and Delete", () => {
    expect(commandForEvent(press("ArrowDown"), grid)).toEqual({ type: "grid-focus", direction: "down" });
    expect(commandForEvent(press("ArrowLeft", { shiftKey: true }), grid)).toEqual({
      type: "grid-extend",
      direction: "left",
    });
    expect(commandForEvent(ctrl("ArrowRight"), grid)).toEqual({ type: "grid-move", direction: "right" });
    expect(run(press(" "), grid)).toBe("grid-select");
    expect(run(ctrl("a"), grid)).toBe("grid-select-all");
    expect(run(press("Delete"), grid)).toBe("grid-delete");
  });

  it("keeps the keys of the app: undo, save and the page keys", () => {
    expect(run(ctrl("z"), grid)).toBe("undo");
    expect(run(ctrl("s"), grid)).toBe("save");
    expect(run(press("End"), grid)).toBe("last-page");
  });

  it("takes no key outside the grid", () => {
    expect(run(press("ArrowDown"))).toBeNull();
    expect(run(press(" "))).toBeNull();
    expect(run(ctrl("a"))).toBeNull();
    expect(run(press("Delete"))).toBe("delete-pending");
  });
});

describe("conflicts (M6)", () => {
  it("shortcut_conflict_blocks_save_and_names_command", () => {
    expect(setKeys("save", { key: "p", ctrl: true, shift: false })).toEqual({
      ok: false,
      conflictWith: "print",
    });
    expect(setKeys("zoom-in", { key: "?", ctrl: false, shift: true })).toEqual({
      ok: false,
      conflictWith: "open-shortcuts",
    });
    expect(setKeys("undo", { key: "y", ctrl: true, shift: false })).toEqual({
      ok: false,
      conflictWith: "redo",
    });
    expect(stored()).toEqual({});
    expect(run(ctrl("s"))).toBe("save");
  });

  it("names the other command when the user gave it the key", () => {
    expect(setKeys("open", { key: "j", ctrl: true, shift: false })).toEqual({ ok: true });
    expect(setKeys("save", { key: "J", ctrl: true, shift: false })).toEqual({
      ok: false,
      conflictWith: "open",
    });
  });

  it("finds the zoom reset key of a Slovak keyboard", () => {
    expect(setKeys("undo", { key: "é", ctrl: true, shift: false, code: "Digit0" })).toEqual({
      ok: false,
      conflictWith: "zoom-reset",
    });
  });

  it("refuses F1 and Ctrl+comma", () => {
    expect(setKeys("zoom-in", { key: "F1", ctrl: false, shift: false })).toEqual({
      ok: false,
      reason: "reserved",
    });
    expect(setKeys("open", { key: ",", ctrl: true, shift: false })).toEqual({
      ok: false,
      reason: "reserved",
    });
    expect(stored()).toEqual({});
  });

  it("is no conflict when a command gets the key that it has", () => {
    expect(setKeys("save", { key: "s", ctrl: true, shift: false })).toEqual({ ok: true });
    expect(setKeys("redo", { key: "y", ctrl: true, shift: false })).toEqual({ ok: true });
    // Only changed keys are stored.
    expect(stored()).toEqual({ redo: { key: "y", ctrl: true, shift: false } });
  });

  it("is no conflict between commands that are never active together", () => {
    const row = (id: string) => SHORTCUT_TABLE.find((candidate) => candidate.id === id)!;
    expect(rowsConflict(row("next-search-match-enter"), row("confirm-next-field"))).toBe(false);
    expect(rowsConflict(row("next-search-match-enter"), row("next-search-match-f3"))).toBe(false);
    expect(rowsConflict(row("save"), { ...row("open"), keys: ["s"] })).toBe(true);
  });

  it("the default table has no conflict in itself", () => {
    const clashes = SHORTCUT_TABLE.flatMap((a) =>
      SHORTCUT_TABLE.filter((b) => rowsConflict(a, b)).map((b) => `${a.id} ${b.id}`),
    );
    expect(clashes).toEqual([]);
  });
});

describe("what a key may be", () => {
  it("letter_without_ctrl_refused_for_save", () => {
    for (const id of ["save", "save-as", "open-search", "open", "close-tab"] as const) {
      expect(setKeys(id, { key: "k", ctrl: false, shift: false })).toEqual({
        ok: false,
        reason: "needs-ctrl",
      });
    }
    expect(setKeys("save", { key: "F2", ctrl: false, shift: false })).toEqual({ ok: true });
    expect(run(press("F2"), textField)).toBe("save");
  });

  it("takes a single letter for a command that never runs in a text field", () => {
    expect(setKeys("next-page", { key: "n", ctrl: false, shift: false })).toEqual({ ok: true });
    expect(run(press("n"))).toBe("next-page");
    expect(run(press("n"), textField)).toBeNull();
    const list = document.createElement("select");
    expect(commandForEvent(press("n"), shortcutFocus(list))).toBeNull();
  });

  it.each([
    ["Escape"],
    ["Tab"],
    ["Enter"],
    [" "],
    ["ArrowUp"],
    ["ArrowDown"],
    ["ArrowLeft"],
    ["ArrowRight"],
    ["Control"],
    ["Dead"],
  ])("refuses %j", (key) => {
    expect(setKeys("zoom-in", { key, ctrl: true, shift: false })).toEqual({
      ok: false,
      reason: "reserved",
    });
  });

  // Plan 177 A3 P4, gap (a) of P3: Windows uses these keys in every text field.
  it.each([["a"], ["c"], ["v"], ["x"], ["C"]])("refuses Ctrl+%s", (key) => {
    expect(setKeys("zoom-in", { key, ctrl: true, shift: false })).toEqual({
      ok: false,
      reason: "reserved",
    });
    expect(stored()).toEqual({});
  });

  it("takes the letter C alone, which is no copy key", () => {
    expect(setKeys("zoom-in", { key: "c", ctrl: false, shift: false })).toEqual({ ok: true });
    expect(run(press("c"))).toBe("zoom-in");
  });

  it("refuses a combination with Alt or the Windows key", () => {
    for (const extra of [{ alt: true }, { meta: true }]) {
      expect(setKeys("zoom-in", { key: "k", ctrl: true, shift: false, ...extra })).toEqual({
        ok: false,
        reason: "reserved",
      });
    }
  });
});

describe("changed keys (M7)", () => {
  it("runs the command with the new key and not with the old one", () => {
    setKeys("save", { key: "j", ctrl: true, shift: false });
    expect(run(ctrl("j"))).toBe("save");
    expect(run(ctrl("s"))).toBeNull();
    expect(keyText("save")).toBe("Ctrl+J");
  });

  it("frees the old key for another command", () => {
    setKeys("save", { key: "j", ctrl: true, shift: false });
    expect(setKeys("open", { key: "s", ctrl: true, shift: false })).toEqual({ ok: true });
    expect(run(ctrl("s"))).toBe("open-file");
  });

  it("replaces both redo keys with the one key of the user", () => {
    setKeys("redo", { key: "j", ctrl: true, shift: false });
    expect(run(ctrl("y"))).toBeNull();
    expect(run(ctrl("Z", { shiftKey: true }))).toBeNull();
    expect(run(ctrl("j"))).toBe("redo");
  });

  it("works for a tool command that had no key", () => {
    setKeys("tool-merge", { key: "m", ctrl: true, shift: true });
    expect(commandForEvent(ctrl("M", { shiftKey: true }), page)).toEqual({
      type: "open-tool",
      tool: "merge",
    });
  });

  it("runs no command while the user records a key", () => {
    setRecording(true);
    expect(run(ctrl("s"))).toBeNull();
    expect(run(press("F1"))).toBeNull();
    setRecording(false);
    expect(run(ctrl("s"))).toBe("save");
  });

  it("works after a restart, from the stored value", async () => {
    setKeys("save", { key: "j", ctrl: true, shift: false });
    const blob = localStorage.getItem("pdf-editor-app")!;
    store({});
    localStorage.setItem("pdf-editor-app", blob);
    await useAppStore.persist.rehydrate();
    expect(run(ctrl("j"))).toBe("save");
    expect(run(ctrl("s"))).toBeNull();
  });

  it("takes over the change of a second tab of the interface", () => {
    localStorage.setItem(
      "pdf-editor-app",
      JSON.stringify({ state: { shortcuts: { save: { key: "j", ctrl: true, shift: false } } }, version: 0 }),
    );
    window.dispatchEvent(new StorageEvent("storage", { key: "pdf-editor-app" }));
    expect(run(ctrl("j"))).toBe("save");
  });
});

describe("reset", () => {
  it("reset_all_restores_defaults", () => {
    setKeys("save", { key: "j", ctrl: true, shift: false });
    setKeys("undo", { key: "k", ctrl: true, shift: false });
    setKeys("tool-split", { key: "l", ctrl: true, shift: false });
    resetAll();
    expect(stored()).toEqual({});
    expect([run(ctrl("s")), run(ctrl("z")), run(ctrl("j")), run(ctrl("k")), run(ctrl("l"))]).toEqual([
      "save",
      "undo",
      null,
      null,
      null,
    ]);
  });

  it("reset_one_blocked_when_default_key_is_taken", () => {
    setKeys("save", { key: "j", ctrl: true, shift: false });
    setKeys("open", { key: "s", ctrl: true, shift: false });
    expect(reset("save")).toEqual({ ok: false, conflictWith: "open" });
    expect(run(ctrl("j"))).toBe("save");
    expect(run(ctrl("s"))).toBe("open-file");
    expect(reset("open")).toEqual({ ok: true });
    expect(reset("save")).toEqual({ ok: true });
    expect(run(ctrl("s"))).toBe("save");
    expect(stored()).toEqual({});
  });
});

describe("damaged stored values", () => {
  const good = { key: "j", ctrl: true, shift: false };

  it.each([
    ["is no object", "Ctrl+Q"],
    ["has no key", { ctrl: true, shift: false }],
    ["has a number for a flag", { key: "q", ctrl: 1, shift: false }],
    ["has a long key name", { key: "quit", ctrl: true, shift: false }],
    ["is null", null],
    ["holds a reserved key", { key: "Escape", ctrl: false, shift: false }],
    ["holds the copy key", { key: "c", ctrl: true, shift: false }],
    ["holds an Alt key", { key: "q", ctrl: true, shift: false, alt: true }],
    ["gives Save a single letter", { key: "q", ctrl: false, shift: false }],
  ])("broken_stored_shortcuts_fall_back_to_defaults when a row %s", (_name, broken) => {
    store({ save: broken, undo: good });
    expect(run(ctrl("c"))).toBeNull();
    expect(run(ctrl("s"))).toBe("save");
    expect(run(ctrl("j"))).toBe("undo");
    expect(run(ctrl("q"))).toBeNull();
  });

  it("ignores a command that does not exist", () => {
    store({ "launch-rocket": good, undo: { key: "k", ctrl: true, shift: false } });
    expect(run(ctrl("j"))).toBeNull();
    expect(run(ctrl("k"))).toBe("undo");
  });

  it("ignores a stored key for a fixed command", () => {
    store({ print: good });
    expect(run(ctrl("p"))).toBe("print");
    expect(run(ctrl("j"))).toBeNull();
  });

  it("uses the default for the second row of one key, and keeps the others", () => {
    store({ save: good, undo: good, open: { key: "k", ctrl: true, shift: false } });
    expect(run(ctrl("j"))).toBe("save");
    expect(run(ctrl("z"))).toBe("undo");
    expect(run(ctrl("k"))).toBe("open-file");
  });

  it.each([["shortcuts is a text", "x"], ["shortcuts is null", null]])("uses all defaults when %s", (_name, value) => {
    useAppStore.setState({ shortcuts: value as unknown as Record<string, unknown> });
    expect(run(ctrl("s"))).toBe("save");
  });

  it("keeps the choice of the user when a default takes the same key later", () => {
    // As after an update: the stored key of Undo is the default key of Open.
    store({ undo: { key: "o", ctrl: true, shift: false } });
    expect(run(ctrl("o"))).toBe("undo");
    expect(currentKeys("open").flatMap((row) => row.keys)).toEqual([]);
    expect(keyText("open")).toBeNull();
    expect(defaultKeys("open").flatMap((row) => row.keys)).toEqual(["o"]);
  });

  it("keeps the other default keys of a command that loses one", () => {
    store({ undo: { key: "=", ctrl: true, shift: false } });
    expect(run(ctrl("="))).toBe("undo");
    expect(run(ctrl("+"))).toBe("zoom-in");
  });
});

// Every key handler of the interface. One that reads the table has no key of
// its own; each other one stays for the reason that this list names.
const HANDLERS: Record<string, string> = {
  "components/opening/DocumentCommandKeys.tsx": "table",
  "components/shell/useShellKeys.ts": "table",
  "components/workspace/PrintShortcutStatus.tsx": "table",
  "components/workspace/useWorkspaceShortcuts.ts": "table",
  "components/workspace/organize/OrganizeGrid.tsx": "table",
  "components/projects/ProjectList.tsx": "Enter and Space open the focused list row",
  "components/settings/ShortcutSettings.tsx": "records the key; Esc cancels and Tab leaves",
  "components/ui/color-wheel.tsx": "arrow keys turn the hue and change the saturation",
  "components/ui/draft-input.tsx": "Enter and Esc take or drop the typed text; asks the table for a command",
  "components/ui/font-picker.tsx": "arrow keys, Home, End and Enter in the font list",
  "components/ui/font-size-field.tsx": "arrow keys, Home, End and Enter in the list of sizes",
  "components/workspace/DetectedFieldFill.tsx": "arrow keys and Esc inside one field box",
  "components/workspace/OwnFieldHandles.tsx": "arrow keys resize the focused handle",
  "components/workspace/PendingAnnotationControls.tsx": "Enter and Esc confirm the open strip",
  "components/workspace/WorkspaceTopBar.tsx": "Enter leaves the page number field",
  "components/workspace/useEscapeDeselects.ts": "Esc clears the selection of a new shape",
  "components/workspace/tools/OwnFieldsSection.tsx": "Esc, Delete and arrow keys on the selected own field",
  "components/workspace/tools/ExtractPanel.tsx": "Enter and Space select the focused page",
};

it("lists every key handler with its reason", () => {
  const sources = import.meta.glob("/src/**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
  const found = Object.entries(sources)
    .filter(([path, text]) => !path.includes("__tests__") && /["']keydown["']|onKeyDown[=:(]/.test(text))
    .map(([path]) => path.replace("/src/", ""));
  expect(found.sort()).toEqual(Object.keys(HANDLERS).sort());
  for (const [path, reason] of Object.entries(HANDLERS)) {
    if (reason !== "table") continue;
    expect(sources[`/src/${path}`], path).not.toMatch(/\.key ===|\.ctrlKey|\.metaKey/);
    expect(sources[`/src/${path}`], path).toContain("commandForEvent(");
  }
});
