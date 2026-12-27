// Plan 177 A5 part F: "Save to send". Makes the flattened copy of an open
// document and puts it at the name that the user chose.
//
// The copy is a work file. The open document takes no part in it: its pending
// items, its Undo, its saved path and its file stay as they are, so this
// module writes to no store.
import { Channel } from "@tauri-apps/api/core";
import {
  commands,
  type FlatCopy,
  type FlatCopyStage,
  type FlattenReport,
} from "@/bindings";
import { fileOnDisk } from "@/lib/documentFiles";
import { inSaveFolder, writePendingAnnotationsCopy } from "@/lib/documentSave";
import { pickTarget } from "@/lib/pickTarget";
import type { Step } from "@/lib/saveSteps";
import { WorkFiles, type CommandError } from "@/lib/workFiles";
import { useDocuments, type DocId } from "@/stores/documentStore";

/** What the user chose for the copy. */
export interface FlatCopyWishes {
  withoutNotes: boolean;
  /** The user confirmed that the copy has no digital signature. */
  signatureMayGo: boolean;
}

export type FlatCopyState =
  | { step: "making"; stage: FlatCopyStage }
  /** The document is signed, and the user did not confirm yet. */
  | { step: "signed" }
  | { step: "failed"; error: CommandError }
  /** The copy is made and checked. `error` is the one of the last try to
   * put it at its name. */
  | { step: "ready"; report: FlattenReport; error?: CommandError }
  | { step: "saved"; path: string };

/** One copy, from its making to its end. */
export interface FlatCopyRun {
  /** Asks for the name and puts the finished copy there. */
  save: () => Promise<void>;
  /** The dialog closes: cancels what runs, then deletes the work files. */
  stop: () => Promise<void>;
}

/** Starts to make the copy. `onChange` hears nothing after `stop`. */
export function startFlatCopy(
  docId: DocId,
  wishes: FlatCopyWishes,
  onChange: (state: FlatCopyState) => void,
): FlatCopyRun {
  const work = new WorkFiles();
  const jobId = crypto.randomUUID();
  let isStopped = false;
  let isSaving = false;
  let copy: FlatCopy | null = null;
  const change = (state: FlatCopyState) => {
    if (!isStopped) onChange(state);
  };

  async function make(): Promise<Step<FlatCopy>> {
    const input = await work.newFile("send");
    if (input.status === "error") return { ok: false, error: input.error };
    const pending = await writePendingAnnotationsCopy(docId, input.data);
    if (!pending.ok) return pending;
    if (isStopped) return { ok: false, error: CANCELLED };
    const args = {
      input: input.data,
      source: fileOnDisk(docId),
      without_notes: wishes.withoutNotes,
      signature_may_go: wishes.signatureMayGo,
      job_id: jobId,
    };
    return stepOf(await commands.makeFlatCopyCmd(args, stages()));
  }

  function stages(): Channel<FlatCopyStage> {
    const channel = new Channel<FlatCopyStage>();
    channel.onmessage = (stage) => {
      change({ step: "making", stage });
      // Rust knows the job from its first message on. A cancel before that
      // message found no job, so it is sent again.
      if (isStopped) void commands.cancelJob(jobId);
    };
    return channel;
  }

  async function put(report: FlattenReport, from: string): Promise<void> {
    const target = await pickTarget({ defaultPath: nameToSend(docId), filters: PDF_FILES }, docId);
    if (target === null || isStopped) return;
    const saved = await caught(async () =>
      stepOf(await commands.saveFlatCopyCmd(from, target, openFiles())),
    );
    change(
      saved.ok ? { step: "saved", path: target } : { step: "ready", report, error: saved.error },
    );
  }

  let running = caught(make).then((made) => {
    if (!made.ok) return change(stateOf(made.error));
    copy = made.value;
    work.add(copy.path);
    change({ step: "ready", report: copy.report });
  });

  return {
    save: () => {
      const made = copy;
      if (made === null || isSaving) return running;
      isSaving = true;
      running = put(made.report, made.path).finally(() => {
        isSaving = false;
      });
      return running;
    },
    stop: async () => {
      isStopped = true;
      await commands.cancelJob(jobId).catch(() => undefined);
      await running;
      await work.deleteAll();
    },
  };
}

const CANCELLED: CommandError = { key: "cancelled", data: {} };

/** The first name that the save dialog shows. */
function nameToSend(docId: DocId): string {
  return inSaveFolder(docId, fileOnDisk(docId).replace(/(\.pdf)?$/i, ".to-send.pdf"));
}

const PDF_FILES = [{ name: "PDF", extensions: ["pdf"] }];

/** The copy is always a new file: it replaces no document that is open, not
 * its original and not its saved file. */
function openFiles(): string[] {
  const files = new Set<string>();
  for (const [docId, { savedPath }] of useDocuments.getState().documents) {
    files.add(docId);
    if (savedPath !== undefined) files.add(savedPath);
  }
  return [...files];
}

function stateOf(error: CommandError): FlatCopyState {
  return error.key === "flat_signed" ? { step: "signed" } : { step: "failed", error };
}

type Answer<T> = { status: "ok"; data: T } | { status: "error"; error: CommandError };

function stepOf<T>(result: Answer<T>): Step<T> {
  return result.status === "ok"
    ? { ok: true, value: result.data }
    : { ok: false, error: result.error };
}

/** A command that gives no answer is an error like another one. */
async function caught<T>(task: () => Promise<Step<T>>): Promise<Step<T>> {
  try {
    return await task();
  } catch (reason) {
    const detail = reason instanceof Error ? reason.message : String(reason);
    return { ok: false, error: { key: "internal", data: { detail } } };
  }
}
