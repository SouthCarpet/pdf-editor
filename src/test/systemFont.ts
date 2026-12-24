import type { SystemFont } from "@/bindings";

/** An installed regular face; a test names what is different. */
export function systemFont(family: string, over: Partial<SystemFont> = {}): SystemFont {
  return {
    family,
    postscript_name: `${family.replace(/ /g, "")}-Regular`,
    style: "Regular",
    weight: 400,
    italic: false,
    monospace: false,
    file_path: `C:/fonts/${family}.ttf`,
    face_index: 0,
    names_itself: true,
    is_standard_14: false,
    ...over,
  };
}
