// Plan 177 A6, controller call 14: a job belongs to the app and not to a page.
// The frame of the app runs here with two tool pages; only Rust is a stand-in.
// Oracle: the call, the brief of part H2 and its table of states.
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { JobProgressEvent } from "@/bindings";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";
import { useJobsStore } from "@/stores/jobsStore";
import { countListeners, emitEvent, emitFileDrop, resetFakeBridge } from "@/test/fakeTauriBridge";
import { renderApp } from "@/test/renderApp";
import { CompressTool } from "../tools/CompressTool";
import { ConvertTool } from "../tools/ConvertTool";
import { MergeTool } from "../tools/MergeTool";
import { UnlockTool } from "../tools/UnlockTool";

type Answer = { status: "ok"; data: unknown } | { status: "error"; error: unknown };
interface Run {
  jobId: string;
  end: (answer: Answer) => Promise<void>;
}

/** Each run of a tool waits here until the test ends it. */
const runs = vi.hoisted(() => [] as Run[]);
const cancelJob = vi.hoisted(() => vi.fn());

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/lib/pickTarget", () => ({ pickTarget: async () => "C:\\out\\result.pdf" }));
vi.mock("@/bindings", () => {
  const hold = ({ job_id }: { job_id: string }) =>
    new Promise((resolve) => {
      runs.push({ jobId: job_id, end: (answer) => act(async () => resolve(answer)) });
    });
  const known: Record<string, unknown> = {
    mergePdfsCmd: hold,
    compressPdfCmd: hold,
    unlockPdfCmd: hold,
    cancelJob,
    detectPdfEncryption: async () => ({ status: "ok", data: true }),
  };
  const quiet = async () => ({ status: "ok", data: [] });
  return { commands: new Proxy(known, { get: (all, name: string) => all[name] ?? quiet }) };
});

const PAGES = {
  "/": () => <p>Home page</p>,
  "/tools/merge": MergeTool,
  "/tools/compress": CompressTool,
  "/tools/unlock": UnlockTool,
  "/tools/convert": ConvertTool,
};
const DONE: Answer = { status: "ok", data: { output_paths: ["C:\\out\\result.pdf"] } };
const CANCELLED: Answer = { status: "error", error: { key: "cancelled", data: null } };

const drop = (...paths: string[]) => act(async () => emitFileDrop({ kind: "drop", paths }));
const say = (event: JobProgressEvent) => act(async () => emitEvent("job:progress", event));
const click = (name: string) =>
  act(async () => void fireEvent.click(screen.getByRole("button", { name })));
const jobs = () => within(screen.getByRole("list", { name: "Jobs of this tool" }));
const rows = () => jobs().queryAllByRole("listitem");

/** Starts one Merge on its page. */
async function startMerge(...files: string[]) {
  await drop(...files);
  await click("Merge");
  return runs[runs.length - 1];
}

beforeEach(async () => {
  resetFakeBridge();
  runs.length = 0;
  cancelJob.mockReset().mockResolvedValue({ status: "ok", data: null });
  useJobsStore.setState({ jobs: new Map() });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  await i18n.changeLanguage("en-GB");
});

describe("a job of a tool page", () => {
  it.each([
    ["Done", DONE],
    ["Failed", { status: "error", error: { key: "pdf_corrupted", data: { detail: "" } } } as Answer],
    ["Cancelled", CANCELLED],
  ])("a_job_reports_its_end_after_the_page_is_left: %s", async (word, answer) => {
    const app = await renderApp(PAGES, "/tools/merge");
    const run = await startMerge("C:\\in\\a.pdf", "C:\\in\\b.pdf");
    await app.goTo("/");
    expect(screen.queryByRole("heading", { name: "Merge" })).toBeNull();

    await say({ type: "progress", job_id: run.jobId, ratio: 0.5 });
    expect(useJobsStore.getState().jobs.get(run.jobId)).toMatchObject({
      status: "running",
      progress: 0.5,
    });

    await run.end(answer);
    await app.goTo("/tools/merge");
    expect(rows()).toHaveLength(1);
    expect(within(rows()[0]).getByText(word)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  });

  it("can be cancelled on its page when the user comes back, and no second run starts", async () => {
    const app = await renderApp(PAGES, "/tools/merge");
    const run = await startMerge("C:\\in\\a.pdf", "C:\\in\\b.pdf");
    await app.goTo("/");
    await app.goTo("/tools/merge");
    await say({ type: "progress", job_id: run.jobId, ratio: 0.25 });
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "25");

    await drop("C:\\in\\c.pdf", "C:\\in\\d.pdf");
    expect(screen.getByRole("button", { name: "Merge" })).toBeDisabled();
    await click("Cancel");
    expect(cancelJob).toHaveBeenCalledExactlyOnceWith(run.jobId);
  });

  it("says that it stops until Rust answers, and shows the result that came first", async () => {
    await renderApp(PAGES, "/tools/merge");
    const run = await startMerge("C:\\in\\a.pdf", "C:\\in\\b.pdf");
    await click("Cancel");
    // An event that was on its way does not hide the word.
    await say({ type: "progress", job_id: run.jobId, ratio: 0.9 });
    expect(within(rows()[0]).getByText("Cancelling")).toBeInTheDocument();

    await run.end(DONE);
    expect(within(rows()[0]).getByText("Done")).toBeInTheDocument();
    expect(useJobsStore.getState().jobs.get(run.jobId)?.outputPaths).toEqual(["C:\\out\\result.pdf"]);
  });

  it("gives the focus back to the button that starts the tool", async () => {
    await renderApp(PAGES, "/tools/merge");
    const run = await startMerge("C:\\in\\a.pdf", "C:\\in\\b.pdf");
    screen.getByRole("button", { name: "Cancel" }).focus();
    await run.end(CANCELLED);
    expect(screen.getByRole("button", { name: "Merge" })).toHaveFocus();
  });

  it("has one listener for the whole app, which goes with the app", async () => {
    const app = await renderApp(PAGES, "/tools/merge");
    await startMerge("C:\\in\\a.pdf", "C:\\in\\b.pdf");
    await app.goTo("/tools/compress");
    expect(countListeners("job:progress")).toBe(1);

    app.unmount();
    await waitFor(() => expect(countListeners("job:progress")).toBe(0));
  });

  it.each([
    ["Compress", "/tools/compress"],
    ["Unlock", "/tools/unlock"],
  ])("%s says that it runs, and can be cancelled", async (name, path) => {
    const app = await renderApp(PAGES, path);
    await drop("C:\\in\\a.pdf");
    await click(name);
    const [run] = runs;
    await say({ type: "started", job_id: run.jobId });
    expect(within(rows()[0]).getByText("Running")).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).toBeNull();

    await app.goTo("/");
    await app.goTo(path);
    await click("Cancel");
    expect(cancelJob).toHaveBeenCalledExactlyOnceWith(run.jobId);
    await run.end(CANCELLED);
    expect(within(rows()[0]).getByText("Cancelled")).toBeInTheDocument();
  });

  it("Compress shows the two sizes, also when its page was left", async () => {
    const app = await renderApp(PAGES, "/tools/compress");
    await drop("C:\\in\\a.pdf");
    await click("Compress");
    await app.goTo("/");
    const data = { output_paths: ["C:\\out\\result.pdf"], before_bytes: 2048, after_bytes: 1024 };
    await runs[0].end({ status: "ok", data });
    await app.goTo("/tools/compress");
    expect(screen.getByText("50.0%")).toBeInTheDocument();
  });

  it("Unlock ends its job and asks again when the password is missing", async () => {
    await renderApp(PAGES, "/tools/unlock");
    await drop("C:\\in\\a.pdf");
    await click("Unlock");
    await runs[0].end({ status: "ok", data: { type: "password_required" } });
    expect(within(rows()[0]).getByText("Failed")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Unlock" })).toBeEnabled();
    expect(screen.getByLabelText(i18n.t("tools:unlock.password_label"))).toBeInTheDocument();
  });
});

describe("the jobs on a tool page", () => {
  it("tool_page_shows_only_own_jobs", async () => {
    const { start, finish } = useJobsStore.getState();
    start("m", "merge", ["C:\\in\\a.pdf", "C:\\in\\b.pdf", "C:\\in\\c.pdf"]);
    start("c", "compress", ["C:\\in\\big.pdf"]);
    start("e", "convert_export", ["C:\\in\\zmluva.pdf"]);
    start("i", "convert_import", ["C:\\in\\photo.png"]);
    finish("c", ["C:\\out\\small.pdf"]);

    const app = await renderApp(PAGES, "/tools/merge");
    expect(rows()).toHaveLength(1);
    expect(jobs().getByText("a.pdf and 2 more")).toBeInTheDocument();

    await app.goTo("/tools/compress");
    expect(rows()).toHaveLength(1);
    expect(jobs().getByText("big.pdf")).toBeInTheDocument();

    // The two directions of Convert have one list. The last job is the first row.
    await app.goTo("/tools/convert");
    expect(rows().map((row) => within(row).getByText(/zmluva|photo/).textContent)).toEqual([
      "photo.png",
      "zmluva.pdf",
    ]);
  });

  it("shows no list with no job of the tool", async () => {
    useJobsStore.getState().start("c", "compress", ["C:\\in\\big.pdf"]);
    await renderApp(PAGES, "/tools/merge");
    expect(screen.queryByRole("list", { name: "Jobs of this tool" })).toBeNull();
  });

  it("keeps two jobs of one tool apart", async () => {
    const { start } = useJobsStore.getState();
    start("one", "merge", ["C:\\in\\a.pdf"]);
    start("two", "merge", ["C:\\in\\b.pdf"]);
    await renderApp(PAGES, "/tools/merge");
    await say({ type: "progress", job_id: "one", ratio: 0.4 });
    act(() => useJobsStore.getState().finish("two", []));

    const [two, one] = rows();
    expect(within(two).getByText("Done")).toBeInTheDocument();
    expect(within(one).getByRole("progressbar")).toHaveAttribute("aria-valuenow", "40");
  });
});
