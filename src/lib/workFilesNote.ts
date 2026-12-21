// Plan 177 A1, fix round 2, finding 4: the note for a work folder of a tool
// run that stays after the run. A tool that runs an external program
// (Compress, Optimize, Export, a Pipeline run) writes into a folder in the
// app work folder. When another program holds a file in it, Rust cannot
// delete the folder, and it holds a copy of the document. Rust then sends
// one event, and the user gets the same short note as for a work file of a
// save that stays (`WorkFiles.deleteAll`). The outcome of the tool does not
// change.
import { useEffect } from "react";
import i18n from "@/i18n";
import { toast } from "@/components/ui/toast";
import { onWorkFilesLeft } from "@/tauri/bridge";

/** Shows the note each time Rust says that a work folder stays. */
export function useWorkFilesLeftNote(): void {
  useEffect(() => {
    let disposed = false;
    let stop: (() => void) | undefined;
    onWorkFilesLeft(() => {
      toast({ title: i18n.t("workspace:save_toast.work_files_left") });
    })
      .then((unlisten) => {
        if (disposed) unlisten();
        else stop = unlisten;
      })
      .catch(() => {
        // Browser-only Vite preview has no Tauri event channel.
      });
    return () => {
      disposed = true;
      stop?.();
    };
  }, []);
}
