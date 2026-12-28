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

  it("update patches an existing job without losing fields", () => {
    useJobsStore.getState().start("j1", "merge", ["a.pdf"]);
    useJobsStore.getState().update("j1", { status: "running", progress: 0.5 });
    const j = useJobsStore.getState().jobs.get("j1");
    expect(j?.status).toBe("running");
    expect(j?.progress).toBe(0.5);
    expect(j?.toolId).toBe("merge");
  });

  it("update on an unknown id is a no-op (does not insert)", () => {
    useJobsStore.getState().update("missing", { status: "running" });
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

  it("clearCompleted keeps running/pending and drops the rest", () => {
    const s = useJobsStore.getState();
    s.start("a", "merge", []);
    s.start("b", "merge", []);
    s.start("c", "merge", []);
    s.update("a", { status: "running" });
    s.finish("b", []);
    s.fail("c", { key: "internal", data: {} });
    useJobsStore.getState().clearCompleted();
    const map = useJobsStore.getState().jobs;
    expect(map.has("a")).toBe(true);
    expect(map.has("b")).toBe(false);
    expect(map.has("c")).toBe(false);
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
