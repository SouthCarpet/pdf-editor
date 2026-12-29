// Fake for `@/tauri/bridge`, the app's own adapter over Tauri's runtime APIs.
//
// Tests replace the seam we own instead of the vendor packages behind it:
//
//   vi.mock("@/tauri/bridge", async () =>
//     (await import("@/test/fakeTauriBridge")).fakeBridge,
//   );
//   import { fakeBridge, emitFileDrop, resetFakeBridge } from "@/test/fakeTauriBridge";
//
// The same module instance backs both the mock and the import, so a test
// configures `fakeBridge.pickPaths` and the component under test sees it.
//
// Defaults model the quiet case: every dialog is cancelled, every command
// returns null, nothing is listening. A test states only what it cares about.
import { vi } from "vitest";
import type { FileDropEvent } from "@/tauri/bridge";

type DropHandler = (event: FileDropEvent) => void;
type OpenPathsHandler = (paths: string[]) => void;

const dropHandlers = new Set<DropHandler>();
const openPathsHandlers = new Set<OpenPathsHandler>();
const workFilesLeftHandlers = new Set<() => void>();
const eventHandlers = new Map<string, Set<(payload: unknown) => void>>();

async function subscribeEvent(
  event: string,
  handler: (payload: unknown) => void,
): Promise<() => void> {
  const handlers = eventHandlers.get(event) ?? new Set();
  eventHandlers.set(event, handlers.add(handler));
  return () => {
    handlers.delete(handler);
  };
}

function subscribeWorkFilesLeft(handler: () => void): () => void {
  workFilesLeftHandlers.add(handler);
  return () => {
    workFilesLeftHandlers.delete(handler);
  };
}

export const fakeBridge = {
  pickPaths: vi.fn<() => Promise<string[]>>(async () => []),
  pickSavePath: vi.fn<() => Promise<string | null>>(async () => null),
  pathExists: vi.fn<(path: string) => Promise<boolean>>(async () => false),
  fileMtimeMs: vi.fn<(path: string) => Promise<number | null>>(async () => null),
  revealSavedFile: vi.fn<(path: string) => Promise<void>>(async () => {}),
  openWebPage: vi.fn<(url: string) => Promise<void>>(async () => {}),
  invokeCommand: vi.fn<(command: string, args?: unknown) => Promise<unknown>>(
    async () => null,
  ),
  listenEvent: vi.fn(subscribeEvent),
  startupPaths: vi.fn<() => Promise<string[]>>(async () => []),
  onOpenPaths: vi.fn(async (handler: OpenPathsHandler) => {
    openPathsHandlers.add(handler);
    return () => {
      openPathsHandlers.delete(handler);
    };
  }),
  onFileDrop: vi.fn(async (handler: DropHandler) => {
    dropHandlers.add(handler);
    return () => {
      dropHandlers.delete(handler);
    };
  }),
  onWorkFilesLeft: vi.fn(async (handler: () => void) => subscribeWorkFilesLeft(handler)),
};

/** Delivers a native OS drop to whatever the app subscribed with `onFileDrop`. */
export function emitFileDrop(event: FileDropEvent): void {
  for (const handler of dropHandlers) handler(event);
}

/** Delivers PDF arguments as if Explorer launched a second app process. */
export function emitOpenPaths(paths: string[]): void {
  for (const handler of openPathsHandlers) handler(paths);
}

/** Delivers the event that Rust sends when a work folder of a tool stays. */
export function emitWorkFilesLeft(): void {
  for (const handler of workFilesLeftHandlers) handler();
}

/** Delivers an event of Rust to whatever the app subscribed with `listenEvent`. */
export function emitEvent(event: string, payload: unknown): void {
  for (const handler of eventHandlers.get(event) ?? []) handler(payload);
}

/** How many places listen to an event of Rust now. */
export function countListeners(event: string): number {
  return eventHandlers.get(event)?.size ?? 0;
}

/** Restores the defaults above. Call from `beforeEach`. */
export function resetFakeBridge(): void {
  dropHandlers.clear();
  openPathsHandlers.clear();
  workFilesLeftHandlers.clear();
  eventHandlers.clear();
  fakeBridge.onWorkFilesLeft
    .mockReset()
    .mockImplementation(async (handler) => subscribeWorkFilesLeft(handler));
  fakeBridge.pickPaths.mockReset().mockResolvedValue([]);
  fakeBridge.pickSavePath.mockReset().mockResolvedValue(null);
  fakeBridge.pathExists.mockReset().mockResolvedValue(false);
  fakeBridge.fileMtimeMs.mockReset().mockResolvedValue(null);
  fakeBridge.revealSavedFile.mockReset().mockResolvedValue(undefined);
  fakeBridge.openWebPage.mockReset().mockResolvedValue(undefined);
  fakeBridge.invokeCommand.mockReset().mockResolvedValue(null);
  fakeBridge.listenEvent.mockReset().mockImplementation(subscribeEvent);
  fakeBridge.startupPaths.mockReset().mockResolvedValue([]);
  fakeBridge.onOpenPaths.mockReset().mockImplementation(async (handler) => {
    openPathsHandlers.add(handler);
    return () => {
      openPathsHandlers.delete(handler);
    };
  });
  fakeBridge.onFileDrop.mockReset().mockImplementation(async (handler) => {
    dropHandlers.add(handler);
    return () => {
      dropHandlers.delete(handler);
    };
  });
}
