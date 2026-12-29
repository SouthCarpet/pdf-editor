import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useJobsStore } from "../jobsStore";

describe("jobsStore", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(1787990400000);
    useJobsStore.setState({ jobs: new Map() });
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("registers a started job in pending state", () => {
    useJobsStore.getState().start("j1", "merge", ["a.pdf", "b.pdf"]);
    const j = useJobsStore.getState().jobs.get("j1");
    expect(j?.status).toBe("pending");
    expect(j?.toolId).toBe("merge");
    // Plan 177 A6, controller call 9: no share is known yet.
    expect(j?.progress).toBeNull();
    expect(j?.inputPaths).toEqual(["a.pdf", "b.pdf"]);
    expect(j?.startedAt).toBe(1787990400000);
  });

  it("an event sets the share and loses no field", () => {
    useJobsStore.getState().start("j1", "merge", ["a.pdf"]);
    useJobsStore.getState().hear({ type: "progress", job_id: "j1", ratio: 0.5 });
    const j = useJobsStore.getState().jobs.get("j1");
    expect(j?.status).toBe("running");
    expect(j?.progress).toBe(0.5);
    expect(j?.toolId).toBe("merge");
  });

  it("an event about an unknown job adds none", () => {
    useJobsStore.getState().hear({ type: "started", job_id: "missing" });
    expect(useJobsStore.getState().jobs.has("missing")).toBe(false);
  });

  it("finish marks job done with progress=1 and stores outputPaths", () => {
    useJobsStore.getState().start("j1", "split", ["src.pdf"]);
    vi.setSystemTime(1787990460000);
    useJobsStore.getState().finish("j1", ["out1.pdf", "out2.pdf"]);
    const j = useJobsStore.getState().jobs.get("j1");
    expect(j?.status).toBe("done");
    expect(j?.progress).toBe(1);
    expect(j?.outputPaths).toEqual(["out1.pdf", "out2.pdf"]);
    expect(j?.finishedAt).toBe(1787990460000);
  });

  it("fail keeps the whole error, with its values", () => {
    const failure = { key: "file_locked", data: { path: "a.pdf" } };
    useJobsStore.getState().start("j1", "compress", ["a.pdf"]);
    useJobsStore.getState().fail("j1", failure);
    const j = useJobsStore.getState().jobs.get("j1");
    expect(j?.status).toBe("error");
    expect(j?.error).toEqual({ key: "file_locked", data: { path: "a.pdf" } });
  });

  // Oracle: the brief of plan 177 A6 H2: "A job that ended stays ended: a late
  // event or a late answer changes nothing."
  it.each([
    ["done", (id: string) => useJobsStore.getState().finish(id, ["out.pdf"])],
    ["error", (id: string) => useJobsStore.getState().fail(id, { key: "internal", data: {} })],
    ["cancelled", (id: string) => useJobsStore.getState().cancel(id)],
  ])("a job that ended as %s stays as it is", (_status, end) => {
    const store = useJobsStore.getState();
    store.start("j1", "merge", ["a.pdf"]);
    end("j1");
    const ended = useJobsStore.getState().jobs.get("j1");
    vi.setSystemTime(1787990460000);

    store.hear({ type: "started", job_id: "j1" });
    store.hear({ type: "progress", job_id: "j1", ratio: 0.5 });
    store.markCancelling("j1");
    store.finish("j1", ["late.pdf"]);
    store.fail("j1", { key: "io_error", data: {} });
    store.cancel("j1");

    expect(useJobsStore.getState().jobs.get("j1")).toEqual(ended);
  });

  it("cancel flips status to cancelled and stamps finishedAt", () => {
    useJobsStore.getState().start("j1", "ocr", ["a.pdf"]);
    vi.setSystemTime(1787990460000);
    useJobsStore.getState().cancel("j1");
    const j = useJobsStore.getState().jobs.get("j1");
    expect(j?.status).toBe("cancelled");
    expect(j?.finishedAt).toBe(1787990460000);
  });
});
