import { describe, it, expect, beforeEach, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  createMemoryHistory,
  createRouter,
  createRootRoute,
  createRoute,
  RouterProvider,
} from "@tanstack/react-router";
import i18n from "@/i18n";
import { useJobsStore } from "@/stores/jobsStore";
import { ProgressList } from "../ProgressList";

/** The list of a page that shows every tool that these tests use. */
const TOOLS = ["merge", "split", "extract", "compress", "convert_import"];

function renderWithProviders(node: React.ReactNode) {
  const qc = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  const rootRoute = createRootRoute({ component: () => <>{node}</> });
  const indexRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: "/",
    component: () => null,
  });
  const router = createRouter({
    routeTree: rootRoute.addChildren([indexRoute]),
    history: createMemoryHistory({ initialEntries: ["/"] }),
  });
  return render(
    <QueryClientProvider client={qc}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

describe("ProgressList", () => {
  beforeEach(() => {
    useJobsStore.setState({ jobs: new Map() });
  });

  it("renders nothing (no list element) when there are no jobs", async () => {
    renderWithProviders(<ProgressList tools={TOOLS} />);
    await waitFor(() => {
      expect(screen.queryByRole("list")).toBeNull();
    });
  });

  it("renders a populated store without an unstable snapshot update loop", async () => {
    useJobsStore.getState().start("j1", "merge", ["a.pdf"]);
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => {});

    try {
      renderWithProviders(<ProgressList tools={TOOLS} />);

      expect(await screen.findByText("Merge")).toBeInTheDocument();
      act(() => {
        useJobsStore.getState().hear({ type: "progress", job_id: "j1", ratio: 0.5 });
      });

      expect(await screen.findByRole("progressbar", { name: "Merge progress" })).toHaveAttribute(
        "aria-valuenow",
        "50",
      );
      expect(
        consoleError.mock.calls.some((call) =>
          call.some((argument) =>
            String(argument).includes("Maximum update depth exceeded"),
          ),
        ),
      ).toBe(false);
    } finally {
      consoleError.mockRestore();
    }
  });

  it("names LibreOffice and its download page when Office conversion cannot run (plan 119)", async () => {
    const url = "https://www.libreoffice.org/download/download-libreoffice/";
    useJobsStore.getState().start("j1", "convert_import", ["a.docx"]);
    useJobsStore.getState().fail("j1", { key: "libreoffice_missing", data: { detail: url } });

    renderWithProviders(<ProgressList tools={TOOLS} />);

    expect(
      await screen.findByText(
        `Office conversion needs LibreOffice, which is not installed. Install it in Settings, Components, or from ${url}, and try again.`,
      ),
    ).toBeInTheDocument();
  });
  // Plan 177 A1, fix round 1, finding 6: every standalone tool shows its
  // result here, so a save into a file that another program holds open
  // shows the translated cause, not "I/O error: file_locked".
  it("shows the translated cause when a tool cannot replace its output file", async () => {
    useJobsStore.getState().start("j1", "compress", ["a.pdf"]);
    useJobsStore.getState().fail("j1", { key: "io_error", data: { detail: "file_locked" } });

    renderWithProviders(<ProgressList tools={TOOLS} />);

    expect(await screen.findByText(i18n.t("errors:file_locked"))).toBeInTheDocument();
    expect(screen.queryByText(/file_locked/)).toBeNull();
  });

  it("marks a running job with a word and a determinate k-progress bar, not a spinner", async () => {
    useJobsStore.getState().start("j1", "merge", ["a.pdf"]);
    act(() => {
      useJobsStore.getState().hear({ type: "progress", job_id: "j1", ratio: 0.25 });
    });
    const { container } = renderWithProviders(<ProgressList tools={TOOLS} />);

    expect(await screen.findByText("Running 25%")).toBeInTheDocument();
    const bar = await screen.findByRole("progressbar", { name: "Merge progress" });
    expect(bar).toHaveClass("k-progress");
    expect(bar.querySelector(".k-progress-fill")).toHaveStyle({ "--k-value": "0.25" });
    expect(container.querySelector(".animate-spin")).toBeNull();
  });

  // Oracle: plan 177 A6, controller call 9: "Ghostscript and LibreOffice give
  // none; then the bar has no percent. No invented numbers."
  it("shows no share for a running job whose tool does not know it", async () => {
    useJobsStore.getState().start("j1", "compress", ["a.pdf"]);
    useJobsStore.getState().hear({ type: "started", job_id: "j1" });

    renderWithProviders(<ProgressList tools={TOOLS} />);

    expect(await screen.findByText("Running")).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).toBeNull();
  });

  it("names each finished state in words (done, failed, cancelled)", async () => {
    const jobs = useJobsStore.getState();
    jobs.start("d", "merge", ["a.pdf"]);
    jobs.finish("d", ["out.pdf"]);
    jobs.start("e", "split", ["b.pdf"]);
    jobs.fail("e", { key: "internal", data: { detail: "" } });
    jobs.start("c", "extract", ["c.pdf"]);
    jobs.cancel("c");

    renderWithProviders(<ProgressList tools={TOOLS} />);

    expect(await screen.findByText("Done")).toBeInTheDocument();
    expect(screen.getByText("Failed")).toBeInTheDocument();
    expect(screen.getByText("Cancelled")).toBeInTheDocument();
  });
});
