// Plan 177 A1, fix round 1, findings 3 and 5 (spec 6.8, Safe save): the work
// files of one save. Every step of a save writes into a new file in the app
// work folder, never into the user's file; `deleteAll` deletes them all when
// the save ends.
import { commands } from "@/bindings";
import i18n from "@/i18n";
import { toast } from "@/components/ui/toast";

/** The error of a failed command, as the bindings give it. */
export interface CommandError {
  key: string;
  data: unknown;
}

export type WorkFileResult =
  | { status: "ok"; data: string }
  | { status: "error"; error: CommandError };

export class WorkFiles {
  private readonly made: string[] = [];

  /** A new path in the work folder. The save deletes the file at its end. */
  async newFile(label: string): Promise<WorkFileResult> {
    const path = await commands.workFilePath(label);
    if (path.status === "ok") this.made.push(path.data);
    return path;
  }

  /**
   * Deletes every work file of the save. Null when nothing stays. A file
   * that another program holds open stays: Rust logs it, and the next app
   * start deletes it. The user then gets one short note, because the file
   * holds a copy of the document. The outcome of the save does not change.
   */
  async deleteAll(): Promise<CommandError | null> {
    if (this.made.length === 0) return null;
    const result = await commands.deleteWorkFiles(this.made);
    if (result.status === "ok") return null;
    console.warn("[save] work files stay until the next start", result.error);
    if (result.error.key === "io_error") {
      toast({ title: i18n.t("workspace:save_toast.work_files_left") });
    }
    return result.error;
  }
}
