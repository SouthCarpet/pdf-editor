// Plan 177 A3 P4: the page on screen stays through a timed save. The file is
// new, but the app draws the pending items on top of the base copy, so a new
// load would only move the page. A manual save and a discard load the file.
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { workingSource } from "@/lib/documentFiles";
import { useDocuments } from "@/stores/documentStore";
import { usePdfDocument } from "../usePdfDocument";
import { useShownFile } from "../useShownFile";

const readFile = vi.hoisted(() => vi.fn(async (_path: string) => new Uint8Array([1])));
vi.mock("@tauri-apps/plugin-fs", () => ({ readFile }));
vi.mock("pdfjs-dist", () => ({
  GlobalWorkerOptions: {},
  getDocument: () => ({ promise: Promise.resolve({ numPages: 1, destroy: vi.fn() }) }),
}));

const DOC = "A:\\docs\\contract.pdf";
const SAVED = "A:\\docs\\saved.pdf";
const BASE = "W:\\base-copies\\base-1.pdf";
const STAMP = { size_bytes: 1, modified_ms: 1 };

/** The same use as in `WorkspaceRoute`. */
function useViewer() {
  const { source, revision } = useShownFile(DOC);
  return usePdfDocument(DOC, source, revision, workingSource);
}

const readPaths = () => readFile.mock.calls.map(([path]) => path);

function timedSave(): void {
  const { startTimedSave, finishTimedSave } = useDocuments.getState();
  startTimedSave(DOC, { path: BASE, stamp: STAMP, source_stamp: STAMP });
  finishTimedSave(DOC, {
    basePath: BASE,
    written: { annotations: [], formValues: null, refs: [] },
    savedAt: 1,
    stamp: STAMP,
  });
}

it("a timed save does not load the page again; a discard shows the file", async () => {
  useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
  useDocuments.getState().setSavedPath(DOC, SAVED, STAMP);
  const { result } = renderHook(useViewer);
  await waitFor(() => expect(result.current).not.toBeNull());
  const shown = result.current;

  act(timedSave);
  expect(result.current).toBe(shown);
  expect(readPaths()).toEqual([SAVED]);

  act(() => useDocuments.getState().dropTimedSave(DOC));
  await waitFor(() => expect(readPaths()).toEqual([SAVED, SAVED]));
});

it("a viewer that opens after a timed save reads the base copy", async () => {
  readFile.mockClear();
  act(timedSave);
  const { result } = renderHook(useViewer);
  await waitFor(() => expect(result.current).not.toBeNull());

  expect(readPaths()).toEqual([BASE]);
});
