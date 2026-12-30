import { useCallback } from "react";
import { revealSavedFile } from "@/tauri/bridge";
import { useOpenFiles } from "./openFilesContext";

/** Shows a result in its folder. When none of `paths` is there any more, the
 * app says so with the message of a file that does not open. */
export function useShowInFolder(): (paths: readonly string[]) => Promise<void> {
  const { sayNotFound } = useOpenFiles();
  return useCallback(
    async (paths) => {
      if (!(await showFirstOf(paths))) sayNotFound(paths[0]);
    },
    [sayNotFound],
  );
}

/** Shows the first file that is still there. False when none is. */
async function showFirstOf(paths: readonly string[]): Promise<boolean> {
  for (const path of paths) {
    try {
      await revealSavedFile(path);
      return true;
    } catch {
      // This one was moved or deleted.
    }
  }
  return false;
}
