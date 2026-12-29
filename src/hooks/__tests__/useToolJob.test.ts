import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderHook, act } from "@testing-library/react";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const cancelJobMock = vi.fn();
vi.mock("@/tauri/commands", () => ({
  commands: {
    cancelJob: (...args: unknown[]) => cancelJobMock(...args),
  },
}));

import { emitEvent, resetFakeBridge } from "@/test/fakeTauriBridge";
import { startJobListener } from "@/lib/jobs";
import type { JobProgressEvent } from "@/tauri/commands";
import { useToolJob } from "../useToolJob";
import { useJobsStore } from "@/stores/jobsStore";

type Result = Awaited<ReturnType<Parameters<ReturnType<typeof useToolJob>["run"]>[0]>>;

const onlyJob = () => Array.from(useJobsStore.getState().jobs.values())[0];

/** A tool that runs until the test ends it. `emit` sends an event of Rust. */
async function startTool() {
  let end: (result: Result) => void = () => {};
  const { result } = renderHook(() => useToolJob("merge"));
  let run: Promise<unknown> | undefined;
  await act(async () => {
    run = result.current.run(
      () =>
        new Promise((resolve) => {
          end = resolve;
        }),
      ["a.pdf"],
    );
  });
  return {
    hook: result,
    emit: (event: JobProgressEvent) => act(() => emitEvent("job:progress", event)),
    end: (answer: Result) =>
      act(async () => {
        end(answer);
        await run;
      }),
  };
}

describe("useToolJob", () => {
  let stopListener = () => {};

  beforeEach(() => {
    useJobsStore.setState({ jobs: new Map() });
    resetFakeBridge();
    cancelJobMock.mockReset().mockResolvedValue({ status: "ok", data: null });
    stopListener = startJobListener();
  });

  afterEach(() => stopListener());

  it("gives the command the id of the job in the list and keeps its outputs", async () => {
    const command = vi.fn(async (_jobId: string) => ({
      status: "ok" as const,
      data: { output_paths: ["out.pdf"] },
    }));
    const { result } = renderHook(() => useToolJob("merge"));

    await act(() => result.current.run(command, ["a.pdf"]));

    expect(command).toHaveBeenCalledExactlyOnceWith(onlyJob().id);
    expect(onlyJob()).toMatchObject({ status: "done", outputPaths: ["out.pdf"] });
  });

  it("records the error key and detail in the jobs store when the command fails", async () => {
    const tool = await startTool();

    await tool.end({ status: "error", error: { key: "sidecar_failed", data: { detail: "boom" } } });

    expect(onlyJob()).toMatchObject({
      status: "error",
      error: { key: "sidecar_failed", data: { detail: "boom" } },
    });
  });

  it("records a thrown error as an internal one", async () => {
    const { result } = renderHook(() => useToolJob("merge"));

    await act(() => result.current.run(() => Promise.reject(new Error("no window")), ["a.pdf"]));

    expect(onlyJob()).toMatchObject({
      status: "error",
      error: { key: "internal", data: { detail: "no window" } },
    });
  });

  // Oracle: plan 177 A6, controller call 9: a share only where Rust sends one.
  it("shows the share that Rust sends, and none before it", async () => {
    const tool = await startTool();
    expect(onlyJob()).toMatchObject({ status: "pending", progress: null });

    tool.emit({ type: "started", job_id: onlyJob().id });
    expect(onlyJob()).toMatchObject({ status: "running", progress: null });

    tool.emit({ type: "progress", job_id: onlyJob().id, ratio: 0.5 });
    expect(onlyJob()).toMatchObject({ status: "running", progress: 0.5 });
  });

  it("ignores a progress event addressed to a different job", async () => {
    const tool = await startTool();

    tool.emit({ type: "progress", job_id: "some-other-job", ratio: 0.9 });

    expect(onlyJob()).toMatchObject({ status: "pending", progress: null });
  });

  it("cancels the running job in Rust and shows it as cancelled", async () => {
    const tool = await startTool();

    await act(() => tool.hook.current.cancelActive());
    expect(cancelJobMock).toHaveBeenCalledExactlyOnceWith(onlyJob().id);

    await tool.end({ status: "error", error: { key: "cancelled", data: {} } });
    expect(onlyJob().status).toBe("cancelled");
    expect(onlyJob().error).toBeUndefined();
  });

  it("cancelActive is a no-op when no job is running", async () => {
    const { result } = renderHook(() => useToolJob("merge"));
    await act(async () => {
      await result.current.cancelActive();
    });
    expect(cancelJobMock).not.toHaveBeenCalled();
  });
});
