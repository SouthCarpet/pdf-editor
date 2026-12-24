import { useEffect, useState } from "react";
import { commands } from "@/bindings";

/** Typing asks once, after a short rest. */
export const ASK_AFTER_MS = 300;

/** What a save would find wrong with this font for this text. */
export type FontProblem = { characters: string[] } | "not_available" | null;

async function askFor(postscriptName: string, text: string): Promise<FontProblem> {
  try {
    const answer = await commands.missingCharactersCmd(postscriptName, text);
    if (answer.status === "ok") return answer.data.length > 0 ? { characters: answer.data } : null;
    return answer.error.key === "font_not_available" ? "not_available" : null;
  } catch {
    // The save tells the reason when it fails too.
    return null;
  }
}

/** Tells while the user types that a font cannot write a character, or that
 * the font is gone. */
export function useMissingCharacters(postscriptName: string, text: string): FontProblem {
  const [found, setFound] = useState<{ font: string; problem: FontProblem }>({ font: "", problem: null });

  useEffect(() => {
    let current = true;
    const timer = setTimeout(async () => {
      const problem = await askFor(postscriptName, text);
      if (current) setFound({ font: postscriptName, problem });
    }, ASK_AFTER_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [postscriptName, text]);

  // The answer for another font says nothing about this one.
  return found.font === postscriptName ? found.problem : null;
}
