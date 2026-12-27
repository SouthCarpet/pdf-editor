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

  /** A work file that a command made. */
  add(path: string): void {
    this.made.push(path);
  }

  /**
   * Deletes every work file of the save. Null when nothing stays. A file
   * that another program holds open stays: Rust logs it, and a later app
   * start deletes it when the file is free. The user then gets one short
   * note, because the file holds a copy of the document.
   *
   * This call never rejects (plan 177 A1, fix round 2, finding 1). The save
   * is on disk before the cleanup starts, so a cleanup that fails in any way
   * is a result of its own and must not look like a failed save.
   */
  async deleteAll(): Promise<CommandError | null> {
    if (this.made.length === 0) return null;
    const error = await deleteFiles(this.made);
    if (error === null) return null;
    console.warn("[save] work files stay until a later start", error);
    if (mayLeaveFiles(error)) toast({ title: i18n.t("workspace:save_toast.work_files_left") });
    return error;
  }
}

/** The error of the delete command, or null. A rejected call (the command
 * did not answer) is an `internal` error with the reason as its detail. */
async function deleteFiles(paths: string[]): Promise<CommandError | null> {
  try {
    const result = await commands.deleteWorkFiles(paths);
    return result.status === "ok" ? null : result.error;
  } catch (reason) {
    const detail = reason instanceof Error ? reason.message : String(reason);
    return { key: "internal", data: { detail } };
  }
}

/** False only when Rust refused a path that is not a work file: nothing of
 * the save stays in the work folder then. Any other failure can leave a
 * copy of the document, so the user is told. */
function mayLeaveFiles(error: CommandError): boolean {
  return error.key !== "invalid_argument";
}
