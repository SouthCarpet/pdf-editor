// The fonts that the text tools offer. One list for the whole window: the
// panel and the bar on the page show the same fonts. Rust keeps its own list,
// so a second read is quick and finds a font that was just installed.
import { create } from "zustand";
import { commands, type SystemFont } from "@/bindings";
import { STANDARD_TEXT_FAMILIES, standardFontPostScriptName } from "@/components/workspace/standardTextStyle";

const BOLD_FROM = 600;

/** The faces that every PDF reader has. They need no list and no file. */
export const STANDARD_FACES: readonly SystemFont[] = STANDARD_TEXT_FAMILIES.flatMap((family) =>
  [false, true].flatMap((bold) =>
    [false, true].map((italic) => ({
      family,
      postscript_name: standardFontPostScriptName(family, bold, italic),
      style: `${bold ? "Bold" : ""}${italic ? "Italic" : ""}` || "Regular",
      weight: bold ? 700 : 400,
      italic,
      monospace: family === "Courier",
      file_path: "",
      face_index: 0,
      names_itself: true,
      is_standard_14: true,
    })),
  ),
);

interface FontListState {
  /** `failed` when no installed font could be read. */
  state: "loading" | "ready" | "failed";
  /** The standard families are here in every state. */
  fonts: readonly SystemFont[];
  /** Installed families that a PDF cannot hold. */
  hiddenFamilies: number;
  /** Reads the list. Two calls at the same time share one read. */
  load: () => Promise<void>;
}

async function readFonts(): Promise<Partial<FontListState> | null> {
  try {
    const answer = await commands.listFontsCmd();
    if (answer.status !== "ok") return null;
    const { fonts, hidden_families } = answer.data;
    if (fonts.every((font) => font.is_standard_14)) return null;
    return { state: "ready", fonts, hiddenFamilies: hidden_families };
  } catch {
    return null;
  }
}

let reading: Promise<void> | null = null;

export const useFontList = create<FontListState>((set, get) => ({
  state: "loading",
  fonts: STANDARD_FACES,
  hiddenFamilies: 0,
  load: () => {
    if (get().state === "failed") set({ state: "loading" });
    reading ??= readFonts().then((next) => {
      reading = null;
      // A list that worked before is better than none.
      set(next ?? (get().state === "ready" ? {} : { state: "failed" }));
    });
    return reading;
  },
}));

export interface FontFamily {
  family: string;
  /** The font has the letters of its own name. */
  namesItself: boolean;
}

/** Symbol and ZapfDingbats have no letters. An item that has one keeps it,
 * but no list offers them and no family gives them for new text. */
const isOffered = (font: SystemFont) => !font.is_standard_14 || font.names_itself;

/** Font names are no words of the language of the app or of the PC: Slovak
 * would put Chiller after Harrington. */
const BY_NAME = new Intl.Collator("en");

/** One entry for each family, by name. */
export function familiesOf(fonts: readonly SystemFont[]): FontFamily[] {
  const families = new Map<string, FontFamily>();
  for (const font of fonts.filter(isOffered)) {
    const known = families.get(font.family);
    families.set(font.family, {
      family: font.family,
      namesItself: font.names_itself || known?.namesItself === true,
    });
  }
  return [...families.values()].sort((a, b) => BY_NAME.compare(a.family, b.family));
}

/** The face of a family for this style, or `null` when it has no such face. */
export function findFace(
  fonts: readonly SystemFont[],
  family: string,
  bold: boolean,
  italic: boolean,
): SystemFont | null {
  const target = bold ? 700 : 400;
  const distance = (font: SystemFont) => Math.abs(font.weight - target);
  return fonts
    .filter(
      (font) => isOffered(font) && font.family === family && font.italic === italic && isBold(font) === bold,
    )
    .reduce<SystemFont | null>((best, font) => (best && distance(best) <= distance(font) ? best : font), null);
}

/** The face that a family gives when the user chooses it: this style, or the
 * nearest style that the family has. */
export function resolveFace(
  fonts: readonly SystemFont[],
  family: string,
  bold: boolean,
  italic: boolean,
): SystemFont | null {
  return (
    findFace(fonts, family, bold, italic) ??
    findFace(fonts, family, bold, false) ??
    findFace(fonts, family, false, italic) ??
    findFace(fonts, family, false, false) ??
    fonts.find((font) => isOffered(font) && font.family === family) ??
    null
  );
}

export function isBold(font: SystemFont): boolean {
  return font.weight >= BOLD_FROM;
}
