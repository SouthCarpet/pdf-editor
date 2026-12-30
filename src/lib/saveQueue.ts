// Plan 177 A3 P4: one queue for the saves of one document. A manual save, a
// tool save, a form save, a timed save and a print copy of the same document
// run one after another. A task reads the pending work and the source file
// when its turn comes, so it never starts from a file that an earlier save
// is about to replace. A file dialog stays outside the queue.
import type { DocId } from "@/stores/documentStore";

/** Runs `task` after the earlier tasks of `docId`. The result, or the error,
 * is the one of `task`; an error does not stop the next task. */
export interface DocumentQueue {
  <T>(docId: DocId, task: () => Promise<T>): Promise<T>;
  /** True when no task of `docId` runs or waits. */
  isFree: (docId: DocId) => boolean;
}

export function createDocumentQueue(): DocumentQueue {
  /** The last task of each document that has one running or waiting. */
  const lastTask = new Map<DocId, Promise<void>>();

  const run: DocumentQueue = (docId, task) => {
    const before = lastTask.get(docId);
    const result = before ? before.then(task) : task();
    const end = result.then(
      () => {},
      () => {},
    );
    lastTask.set(docId, end);
    void end.then(() => {
      if (lastTask.get(docId) === end) lastTask.delete(docId);
    });
    return result;
  };
  run.isFree = (docId) => !lastTask.has(docId);
  return run;
}

export const runInSaveQueue = createDocumentQueue();

export function isSaveQueueFree(docId: DocId): boolean {
  return runInSaveQueue.isFree(docId);
}
