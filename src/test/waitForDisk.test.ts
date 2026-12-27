// Finding F7 of the check of plan 177 A5: a disk test waits for a real program,
// and the 1000 ms of `vi.waitFor` were too short on a busy PC.
import { afterEach, expect, it, vi } from "vitest";
import { waitForDisk } from "./waitForDisk";

const DISK_TESTS = import.meta.glob<string>("/src/**/*.disk.test.{ts,tsx}", {
  eager: true,
  query: "?raw",
  import: "default",
});

afterEach(() => vi.useRealTimers());

it("waitForDisk_waits_for_a_program_that_needs_4_seconds", async () => {
  vi.useFakeTimers();
  let isDone = false;
  setTimeout(() => (isDone = true), 4000);

  const waiting = waitForDisk(() => expect(isDone).toBe(true));
  await vi.advanceTimersByTimeAsync(4100);
  await waiting;

  expect(isDone).toBe(true);
});

it("waitForDisk_gives_up_after_5_seconds", async () => {
  vi.useFakeTimers();

  const waiting = waitForDisk(() => expect("never").toBe("done"));
  const failure = expect(waiting).rejects.toThrow("never");
  await vi.advanceTimersByTimeAsync(5100);

  await failure;
});

it("no_disk_test_calls_vi_waitFor_itself", () => {
  const direct = Object.entries(DISK_TESTS)
    .filter(([, source]) => /\bvi\s*\.\s*waitFor\b/.test(source))
    .map(([path]) => path);

  expect(Object.keys(DISK_TESTS)).toContain("/src/lib/__tests__/flatCopy.disk.test.ts");
  expect(direct).toEqual([]);
});
