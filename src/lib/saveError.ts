// Plan 177 A1, fix round 1, finding 6: the text of a failed save. Every UI
// branch that shows the result of a write into a place the user chose uses
// it, so a file that is open in another program, a full disk or a refused
// write shows the same translated cause everywhere.
import i18n from "@/i18n";
import type { CommandError } from "@/lib/workFiles";

/** The `detail` values of Rust `SaveError` (util/atomic_write.rs). */
const SAVE_ERROR_DETAILS: readonly string[] = ["file_locked", "disk_full", "access_denied"];

/**
 * The message key of an atomic-save failure: an `io_error` whose detail is
 * `file_locked`, `disk_full` or `access_denied`. Null for any other error,
 * so the caller keeps its own message.
 */
export function saveErrorMessageKey(error: CommandError): string | null {
  if (error.key !== "io_error") return null;
  const detail = (error.data as { detail?: unknown } | null)?.detail;
  return typeof detail === "string" && SAVE_ERROR_DETAILS.includes(detail)
    ? `errors:${detail}`
    : null;
}

/** The translated cause of a failed command: the atomic-save message when it
 * is one (file locked, disk full, access denied), else the error's own. */
export function saveErrorText(error: CommandError): string {
  const key = saveErrorMessageKey(error);
  if (key) return i18n.t(key);
  const data = typeof error.data === "object" && error.data !== null ? error.data : {};
  return i18n.t(`errors:${error.key}`, { ...data, defaultValue: error.key });
}

/** True for the `{ key, data }` error of a generated command. */
export function isCommandError(value: unknown): value is CommandError {
  return (
    typeof value === "object" &&
    value !== null &&
    "key" in value &&
    typeof (value as { key: unknown }).key === "string"
  );
}
