// Plan 177 A5 part C: "Sign with certificate" for an open document.
//
// The signed copy is a new file. The open document takes no part in it: its
// pending items, its Undo, its saved path and its file stay as they are, so
// this module writes to no store.
import { commands } from "@/bindings";
import { fileOnDisk } from "@/lib/documentFiles";
import { inSaveFolder, writePendingAnnotationsCopy } from "@/lib/documentSave";
import { CANCELLED, caught, PDF_FILES, signCopy, type SignOrder } from "@/lib/newCopy";
import { pickTarget } from "@/lib/pickTarget";
import { hasPendingWork, timedSaveOf } from "@/lib/saveSnapshot";
import type { Step } from "@/lib/saveSteps";
import { WorkFiles, type CommandError } from "@/lib/workFiles";
import type { DocId } from "@/stores/documentStore";

export type SigningState =
  /** `error` is the one of the last try. A cancel is no error. */
  | { step: "choosing"; error?: CommandError }
  /** Windows or a card can ask the user for a PIN now. */
  | { step: "waiting" }
  | { step: "signed"; path: string };

/** The signatures of one open dialog. */
export interface Signing {
  /** Asks for the name of the new file, then signs. */
  sign: (order: SignOrder) => Promise<void>;
  /** The dialog closes. A window of Windows can stay, but no file comes. */
  stop: () => Promise<void>;
}

/** `onChange` hears nothing after `stop`. */
export function openSigning(docId: DocId, onChange: (state: SigningState) => void): Signing {
  const jobId = crypto.randomUUID();
  let isStopped = false;
  let running: Promise<void> | null = null;
  const change = (state: SigningState) => {
    if (!isStopped) onChange(state);
  };

  async function run(order: SignOrder): Promise<void> {
    const target = await pickTarget({ defaultPath: signedName(docId), filters: PDF_FILES }, docId);
    if (target === null || isStopped) return;
    change({ step: "waiting" });
    const work = new WorkFiles();
    const signed = await caught(() => signTo(target, order, work));
    await work.deleteAll();
    change(signed.ok ? { step: "signed", path: target } : stateAfter(signed.error));
  }

  async function signTo(target: string, order: SignOrder, work: WorkFiles): Promise<Step<unknown>> {
    const input = await bytesToSign(docId, work);
    if (!input.ok) return input;
    if (isStopped) return { ok: false, error: CANCELLED };
    return signCopy(docId, input.value, target, order, jobId);
  }

  return {
    sign: (order) => {
      running ??= run(order).finally(() => {
        running = null;
      });
      return running;
    },
    stop: async () => {
      isStopped = true;
      await commands.cancelJob(jobId).catch(() => undefined);
      await running;
    },
  };
}

function stateAfter(error: CommandError): SigningState {
  return error.key === CANCELLED.key ? { step: "choosing" } : { step: "choosing", error };
}

/** True when the copy gets items that are not a part of the signed file. The
 * items of an automatic save count: they stay pending. */
export function hasItemsForCopy(docId: DocId): boolean {
  return hasPendingWork(docId) || timedSaveOf(docId) !== undefined;
}

/** The file whose bytes are signed. With nothing pending it is the file of the
 * tab as it is, so an older signature in it stays right. */
async function bytesToSign(docId: DocId, work: WorkFiles): Promise<Step<string>> {
  if (!hasItemsForCopy(docId)) return { ok: true, value: fileOnDisk(docId) };
  const file = await work.newFile("sign");
  if (file.status === "error") return { ok: false, error: file.error };
  const written = await writePendingAnnotationsCopy(docId, file.data);
  return written.ok ? { ok: true, value: file.data } : written;
}

/** The first name that the save dialog shows. */
function signedName(docId: DocId): string {
  return inSaveFolder(docId, fileOnDisk(docId).replace(/(\.pdf)?$/i, ".signed.pdf"));
}
