// Plan 177 A6, controller call 14: the overview of jobs in the top bar. The
// frame of the app runs here with real pages; only Rust is a stand-in.
// Oracle: the call, the brief of part H2 and its table of states.
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";
import { useJobsStore } from "@/stores/jobsStore";
import { emitFileDrop, fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { renderApp } from "@/test/renderApp";
import { MergeTool } from "../tools/MergeTool";

const cancelJob = vi.hoisted(() => vi.fn());
const openDocument = vi.hoisted(() => vi.fn());
const endMerge = vi.hoisted(() => ({ now: (_answer: unknown) => {} }));

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/lib/pickTarget", () => ({ pickTarget: async () => "C:\\out\\result.pdf" }));
vi.mock("@/bindings", () => {
  const known: Record<string, unknown> = {
    mergePdfsCmd: () => new Promise((resolve) => (endMerge.now = resolve)),
    cancelJob,
    openDocument,
    signatureState: async () => ({ status: "ok", data: null }),
  };
  const quiet = async () => ({ status: "ok", data: [] });
  return { commands: new Proxy(known, { get: (all, name: string) => all[name] ?? quiet }) };
});

const PAGES = {
  "/": () => <p>Home page</p>,
  "/projects": () => <p>Projects page</p>,
  "/pipeline": () => <p>Pipeline page</p>,
  "/settings": () => <p>Settings page</p>,
  "/workspace/$docId": () => <p>Document page</p>,
  "/tools/merge": MergeTool,
};
const NOT_FOUND = { key: "file_not_found", data: { path: "C:\\out\\gone.pdf" } };

const store = () => useJobsStore.getState();
const button = () => screen.getByRole("button", { name: /^Jobs/ });
const panel = () => screen.getByRole("dialog", { name: "Jobs since the app started" });
const rows = () => within(panel()).queryAllByRole("listitem");
const inRow = (row: HTMLElement, name: string | RegExp) =>
  within(row).getByRole("button", { name });

async function openPanel() {
  await userEvent.click(button());
  return panel();
}

/** One ended Extract with these results. */
function endedJob(...results: string[]) {
  store().start("x", "extract", ["C:\\in\\zmluva.pdf"]);
  store().finish("x", results);
}

beforeEach(async () => {
  resetFakeBridge();
  cancelJob.mockReset().mockResolvedValue({ status: "ok", data: null });
  openDocument.mockReset();
  useJobsStore.setState({ jobs: new Map() });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  await i18n.changeLanguage("en-GB");
});

describe("the overview of jobs", () => {
  it.each([
    ["Escape", () => userEvent.keyboard("{Escape}")],
    ["its button", () => userEvent.click(button())],
    ["a click next to it", () => userEvent.click(document.body)],
  ])("job_overview_close_keeps_job_running: %s", async (_way, close) => {
    await renderApp(PAGES, "/tools/merge");
    await act(async () => emitFileDrop({ kind: "drop", paths: ["C:\\in\\a.pdf", "C:\\in\\b.pdf"] }));
    await userEvent.click(screen.getByRole("button", { name: "Merge" }));
    await openPanel();
    expect(within(rows()[0]).getByText("Waiting")).toBeInTheDocument();

    await close();
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(cancelJob).not.toHaveBeenCalled();
    expect(button()).toHaveAccessibleName("Jobs, 1 running");

    await act(async () =>
      endMerge.now({ status: "ok", data: { output_paths: ["C:\\out\\result.pdf"] } }),
    );
    await openPanel();
    expect(within(rows()[0]).getByText("Done")).toBeInTheDocument();
  });

  it("gives the focus back to its button after Escape", async () => {
    await renderApp(PAGES, "/");
    await openPanel();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(button()).toHaveFocus());
  });

  it.each(["/", "/projects", "/pipeline", "/settings", "/workspace/a", "/tools/merge"])(
    "is in the top bar on %s with the number of running jobs",
    async (path) => {
      store().start("a", "merge", ["C:\\in\\a.pdf"]);
      store().start("b", "compress", ["C:\\in\\b.pdf"]);
      await renderApp(PAGES, path);
      expect(button()).toHaveAccessibleName("Jobs, 2 running");
      expect(within(button()).getByText("2")).toBeInTheDocument();
    },
  );

  it("says that there is no job", async () => {
    await renderApp(PAGES, "/");
    expect(button()).toHaveAccessibleName("Jobs");
    expect(await openPanel()).toHaveTextContent("No jobs yet.");
    expect(within(panel()).queryByRole("list")).toBeNull();
  });

  it("shows 30 jobs of all tools, the newest one first", async () => {
    for (let i = 1; i <= 30; i += 1) store().start(`j${i}`, "merge", [`C:\\in\\part-${i}.pdf`]);
    await renderApp(PAGES, "/");
    await openPanel();
    expect(rows()).toHaveLength(30);
    expect(rows()[0]).toHaveTextContent("part-30.pdf");
    expect(rows()[29]).toHaveTextContent("part-1.pdf");
  });

  it("shows a percent only when the tool gives a share", async () => {
    store().start("a", "merge", ["C:\\in\\a.pdf"]);
    store().start("b", "compress", ["C:\\in\\b.pdf"]);
    store().hear({ type: "started", job_id: "b" });
    store().hear({ type: "progress", job_id: "a", ratio: 0.42 });
    await renderApp(PAGES, "/");
    await openPanel();
    expect(rows()[1]).toHaveTextContent("42%");
    expect(rows()[0]).toHaveTextContent("Running");
    expect(rows()[0]).not.toHaveTextContent("%");
  });

  it("cancels one job, and keeps the button until Rust answers", async () => {
    store().start("a", "merge", ["C:\\in\\a.pdf"]);
    store().start("b", "merge", ["C:\\in\\b.pdf"]);
    await renderApp(PAGES, "/");
    await openPanel();
    const cancel = inRow(rows()[1], "Cancel: Merge, a.pdf");
    await userEvent.click(cancel);
    await userEvent.click(cancel);
    expect(cancelJob).toHaveBeenCalledExactlyOnceWith("a");
    expect(cancel).toHaveAttribute("aria-disabled", "true");
    expect(rows()[1]).toHaveTextContent("Cancelling");
    expect(rows()[0]).toHaveTextContent("Waiting");

    // The work was done before the cancel came: the row says what is true, and
    // the focus goes to the result.
    act(() => store().finish("a", ["C:\\out\\a.pdf"]));
    expect(rows()[1]).toHaveTextContent("Done");
    expect(inRow(rows()[1], /^Open result/)).toHaveFocus();
  });

  it("puts the focus on the row when no button stays in it", async () => {
    store().start("a", "merge", ["C:\\in\\a.pdf"]);
    await renderApp(PAGES, "/");
    await openPanel();
    await userEvent.click(inRow(rows()[0], /^Cancel/));
    act(() => store().cancel("a"));
    expect(rows()[0]).toHaveFocus();
  });
});

describe("a job that ends while the overview is closed", () => {
  it("leaves a mark and a word on the button until the overview opens", async () => {
    store().start("a", "merge", ["C:\\in\\a.pdf"]);
    const app = await renderApp(PAGES, "/tools/merge");
    await app.goTo("/");
    act(() => store().fail("a", { key: "pdf_corrupted", data: { detail: "" } }));
    expect(button()).toHaveAccessibleName("Jobs, a job ended");

    await openPanel();
    expect(rows()[0]).toHaveTextContent("Failed");
    expect(rows()[0]).toHaveTextContent("PDF is corrupted or unsupported.");
    await userEvent.keyboard("{Escape}");
    expect(button()).toHaveAccessibleName("Jobs");
  });

  it("is no news when the user saw it end in the overview", async () => {
    store().start("a", "merge", ["C:\\in\\a.pdf"]);
    await renderApp(PAGES, "/");
    await openPanel();
    act(() => store().finish("a", ["C:\\out\\a.pdf"]));
    await userEvent.keyboard("{Escape}");
    expect(button()).toHaveAccessibleName("Jobs");
  });

  it("is said once to a screen reader, and no share is said", async () => {
    store().start("a", "merge", ["C:\\in\\a.pdf"]);
    await renderApp(PAGES, "/");
    const voice = screen.getByTestId("job-voice");
    act(() => store().hear({ type: "progress", job_id: "a", ratio: 0.3 }));
    const before = voice.textContent;
    act(() => store().hear({ type: "progress", job_id: "a", ratio: 0.6 }));
    expect(voice).toHaveTextContent(before ?? "");
    act(() => store().finish("a", ["C:\\out\\a.pdf"]));
    expect(voice).toHaveTextContent("Merge, a.pdf: Done");
    expect(voice).toHaveAttribute("aria-live", "polite");
  });
});

describe("the result of a job", () => {
  it("opens as a document through the open path of the app", async () => {
    openDocument.mockResolvedValue({
      status: "ok",
      data: { path: "C:\\out\\x.pdf", page_count: 3 },
    });
    endedJob("C:\\out\\x.pdf");
    const app = await renderApp(PAGES, "/");
    await openPanel();
    await userEvent.click(inRow(rows()[0], "Open result: Extract Pages, zmluva.pdf"));
    expect(useDocuments.getState().activeDocId).toBe("C:\\out\\x.pdf");
    await waitFor(() => expect(app.place()).toMatch(/^\/workspace\//));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  // One message at a time, the same one for both buttons (plan 177 A6, call 34).
  it("that is gone says so once, for both buttons", async () => {
    openDocument.mockResolvedValue({ status: "error", error: NOT_FOUND });
    fakeBridge.revealSavedFile.mockRejectedValue(new Error("not found"));
    endedJob("C:\\out\\gone.pdf");
    await renderApp(PAGES, "/");
    await openPanel();
    await userEvent.click(inRow(rows()[0], /^Open result/));
    const message = (await screen.findByRole("alert")).textContent;
    expect(message).toContain("gone.pdf");

    await userEvent.click(inRow(rows()[0], /^Show in folder/));
    await waitFor(() => expect(fakeBridge.revealSavedFile).toHaveBeenCalledWith("C:\\out\\gone.pdf"));
    expect((await screen.findAllByRole("alert")).map((one) => one.textContent)).toEqual([message]);
    expect(rows()[0]).not.toHaveTextContent(/no longer|not found/i);
  });

  it("of 40 files says the number and shows the first file that is still there", async () => {
    const files = Array.from({ length: 40 }, (_, i) => `C:\\out\\page-${i + 1}.pdf`);
    fakeBridge.revealSavedFile.mockRejectedValueOnce(new Error("not found"));
    endedJob(...files);
    await renderApp(PAGES, "/");
    await openPanel();
    expect(rows()[0]).toHaveTextContent("40 files");
    expect(within(rows()[0]).queryByRole("button", { name: /^Open result/ })).toBeNull();

    await userEvent.click(inRow(rows()[0], /^Show in folder/));
    expect(fakeBridge.revealSavedFile).toHaveBeenLastCalledWith("C:\\out\\page-2.pdf");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("that is no PDF has only the button for its folder", async () => {
    endedJob("C:\\out\\zmluva.docx");
    await renderApp(PAGES, "/");
    await openPanel();
    expect(within(rows()[0]).getAllByRole("button")).toHaveLength(1);
    fireEvent.click(inRow(rows()[0], /^Show in folder/));
    expect(fakeBridge.revealSavedFile).toHaveBeenCalledWith("C:\\out\\zmluva.docx");
  });
});
