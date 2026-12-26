// Plan 177 A1, fix round 1, finding 6: the text of a failed save. Every UI
// branch that shows the result of a write into a place the user chose uses
// it, so a file that is open in another program, a full disk or a refused
// write shows the same translated cause everywhere.
//
// Fix round 2, finding 3: a read keeps the same cause, and every branch that
// shows the error of a command uses one of the functions of this file. No
// branch shows the raw `{ key, data }` value or the raw word of a cause.
import i18n from "@/i18n";
import type { CommandError } from "@/lib/workFiles";

/** The `detail` values of Rust `SaveError` (util/atomic_write.rs). */
const SAVE_ERROR_DETAILS: readonly string[] = [
  "file_locked",
  "disk_full",
  "access_denied",
  "target_changed",
  "signed_file_kept",
];

/**
 * The message key of an atomic-save failure: an `io_error` whose detail is
 * one of `SAVE_ERROR_DETAILS`. Null for any other error, so the caller keeps
 * its own message.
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
  const data = { ...(typeof error.data === "object" ? error.data : null) } as Record<string, unknown>;
  // The error of one page holds the error that stopped it (`ocr_page_failed`).
  if (isCommandError(data.cause)) data.cause = saveErrorText(data.cause);
  return i18n.t(`errors:${error.key}`, { ...data, defaultValue: error.key });
}

/**
 * The text of a failed command for the UI. The `{ key, data }` error of a
 * generated command gives its translated message, with the cause of a lock,
 * a full disk or a refused access. Any other value gives its own message.
 */
export function commandErrorText(error: unknown): string {
  if (isCommandError(error)) return saveErrorText(error);
  return error instanceof Error ? error.message : String(error);
}

/**
 * The text of a failed command for a panel that shows the detail alone: the
 * translated cause of a lock, a full disk or a refused access, else the
 * detail of the error, else its translated message.
 */
export function commandErrorDetail(error: unknown): string {
  if (!isCommandError(error)) return commandErrorText(error);
  const cause = saveErrorMessageKey(error);
  if (cause) return i18n.t(cause);
  const detail = (error.data as { detail?: unknown } | null)?.detail;
  return typeof detail === "string" ? detail : saveErrorText(error);
}

/**
 * The text of an error that came as two fields, its key and its detail: a
 * Pipeline report row and a Pipeline error event. The detail fills the
 * placeholder of the message of the key.
 */
export function keyedErrorText(key: string, detail: string | null): string {
  const text = detail ?? "";
  return saveErrorText({ key, data: { detail: text, feature: text, font: text } });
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
