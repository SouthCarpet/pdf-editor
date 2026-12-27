// Plan 177 A5: what "Save to send" and "Sign with certificate" share. Both
// make a new file from an open document. The new file replaces no document
// that is open, and Rust checks that again.
import { commands } from "@/bindings";
import { fileOnDisk } from "@/lib/documentFiles";
import type { Step } from "@/lib/saveSteps";
import type { CommandError } from "@/lib/workFiles";
import { useDocuments, type DocId } from "@/stores/documentStore";

export const PDF_FILES = [{ name: "PDF", extensions: ["pdf"] }];

export const CANCELLED: CommandError = { key: "cancelled", data: {} };

/** Each open document, its original and its saved file. */
export function openFiles(): string[] {
  const files = new Set<string>();
  for (const [docId, { savedPath }] of useDocuments.getState().documents) {
    files.add(docId);
    if (savedPath !== undefined) files.add(savedPath);
  }
  return [...files];
}

type Answer<T> = { status: "ok"; data: T } | { status: "error"; error: CommandError };

export function stepOf<T>(result: Answer<T>): Step<T> {
  return result.status === "ok"
    ? { ok: true, value: result.data }
    : { ok: false, error: result.error };
}

/** A command that gives no answer is an error like another one. */
export async function caught<T>(task: () => Promise<Step<T>>): Promise<Step<T>> {
  try {
    return await task();
  } catch (reason) {
    const detail = reason instanceof Error ? reason.message : String(reason);
    return { ok: false, error: { key: "internal", data: { detail } } };
  }
}

/** What the user chose for one signature. */
export interface SignOrder {
  /** SHA-256 of the certificate, from the list that the user saw. */
  certificate: string;
  /** The user agreed to a certificate that is out of date. */
  outOfDateIsFine: boolean;
  /** The user agreed that the pending items break an older signature. */
  olderMayBreak: boolean;
}

/** Writes the signed `input` to `target`. The signature is the last write:
 * nothing touches the target after it. */
export async function signCopy(
  docId: DocId,
  input: string,
  target: string,
  order: SignOrder,
  jobId: string
): Promise<Step<unknown>> {
  return stepOf(
    await commands.signCopyCmd({
      input,
      source: fileOnDisk(docId),
      target,
      keep: openFiles(),
      certificate: order.certificate,
      out_of_date_is_fine: order.outOfDateIsFine,
      older_may_break: order.olderMayBreak,
      job_id: jobId,
    })
  );
}
