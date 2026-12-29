import type { TFunction } from "i18next";
import type { ShortcutBinding, ShortcutGroup } from "./shortcuts";

export const SHORTCUT_GROUP_ORDER: readonly ShortcutGroup[] = [
  "navigation",
  "forms",
  "edit",
  "organize",
  "view",
  "file",
  "tools",
];

const KEY_NAMES: Readonly<Record<string, string>> = {
  PageUp: "PgUp",
  PageDown: "PgDn",
  Escape: "Esc",
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
  NumpadAdd: "Num +",
  NumpadSubtract: "Num -",
};

/** Produces display tokens only from a registered row. Plus and slash tokens
 * are separators; every other token is rendered as a key chip. */
export function formatKeys(row: ShortcutBinding): string[] {
  const modifiers = [
    ...(row.modifier === "ctrl" ? ["Ctrl"] : []),
    ...(row.shift === true ? ["Shift"] : []),
  ];
  // A code without a name is another way to press a listed key.
  const named = (row.codes ?? []).filter((code) => code in KEY_NAMES);
  const alternatives = [...row.keys, ...named].map(
    (key) => KEY_NAMES[key] ?? (key.length === 1 ? key.toUpperCase() : key),
  );
  if (alternatives.length === 0) return [];
  const tokens: string[] = [];
  for (const modifier of modifiers) {
    if (tokens.length > 0) tokens.push("+");
    tokens.push(modifier);
  }
  if (tokens.length > 0) tokens.push("+");
  alternatives.forEach((key, index) => {
    if (index > 0) tokens.push("/");
    tokens.push(key);
  });
  return tokens;
}

/** The name of a key that has no letter of its own on a key cap. */
export function keyCap(token: string, t: TFunction<"workspace">): string {
  if (token === ",") return t("workspace:shortcuts.comma");
  return token === " " ? t("workspace:shortcuts.space") : token;
}

/** One literal key per group, so the i18n check sees every key. */
const GROUP_TITLES: Record<ShortcutGroup, (t: TFunction<"workspace">) => string> = {
  navigation: (t) => t("workspace:shortcuts.groups.navigation"),
  forms: (t) => t("workspace:shortcuts.groups.forms"),
  edit: (t) => t("workspace:shortcuts.groups.edit"),
  organize: (t) => t("workspace:shortcuts.groups.organize"),
  view: (t) => t("workspace:shortcuts.groups.view"),
  file: (t) => t("workspace:shortcuts.groups.file"),
  tools: (t) => t("workspace:shortcuts.groups.tools"),
};

export function groupTitle(t: TFunction<"workspace">, group: ShortcutGroup): string {
  return GROUP_TITLES[group](t);
}

export function shortcutTranslationKey(row: ShortcutBinding): string {
  return row.labelKey.includes(":") ? row.labelKey : `workspace:${row.labelKey}`;
}
