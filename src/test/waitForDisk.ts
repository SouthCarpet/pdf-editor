import { vi } from "vitest";

/** `vi.waitFor` gives up after 1000 ms. A real program writes the file here,
 * and on a busy PC its start alone can take longer. */
const LIMIT_MS = 5000;

/** Waits until `check` throws no more, for a test that runs a real program. */
export function waitForDisk<T>(check: () => T | Promise<T>): Promise<T> {
  return vi.waitFor(check, { timeout: LIMIT_MS });
}
