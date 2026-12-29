// Plan 062 T1.3: the active workspace document enters the existing compare
// route as the left side, then the user chooses the right side from disk or
// from another open tab. The expected labels and state come from the binding
// brief's R1-R4 contract.
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createMemoryHistory, createRouter, RouterProvider } from "@tanstack/react-router";
import i18n from "@/i18n";
import { routeTree } from "@/routeTree.gen";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";

const DOC_A = "A:\\docs\\a.pdf";
const DOC_B = "A:\\docs\\b.pdf";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const commandFakes = vi.hoisted(() => ({
  // No signature: the default answer of the proxy, a list, is not an answer here.
  signatureState: vi.fn(async () => ({ status: "ok", data: null })),
  openDocument: vi.fn(),
  pageIsImageCmd: vi.fn(),
  sessionSave: vi.fn(),
  compareVisualCmd: vi.fn(),
  compareTextCmd: vi.fn(),
  cancelJob: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  Channel: class {},
  commands: new Proxy(commandFakes, {
    get(target, property: string) {
      if (property in target) return target[property as keyof typeof target];
      return vi.fn(async () => ({ status: "ok", data: [] }));
    },
  }),
}));

vi.mock("@/hooks/usePdfDocument", () => ({
  usePdfDocument: (path: string | null) =>
    path
      ? {
          pdf: {
            path,
            numPages: 1,
            getPage: async () => ({
              getViewport: () => ({ width: 600, height: 850 }),
            }),
          },
          numPages: 1,
        }
      : null,
}));

vi.mock("@/components/workspace/PdfViewer", () => ({
  PdfViewer: () => <div data-testid="pdf-page" />,
}));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";

function addDocument(path: string) {
  useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false });
}

function renderWorkspace(initialEntry: string) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } });
  const router = createRouter({
    routeTree,
    history: createMemoryHistory({ initialEntries: [initialEntry] }),
  });
  const view = render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router as never} />
    </QueryClientProvider>,
  );
  return { ...view, router };
}

describe("workspace compare flow", () => {
  beforeAll(() => {
    if (typeof window.matchMedia !== "function") {
      Object.defineProperty(window, "matchMedia", {
        value: (query: string) => ({
          matches: false,
          media: query,
          onchange: null,
          addListener: () => {},
          removeListener: () => {},
          addEventListener: () => {},
          removeEventListener: () => {},
          dispatchEvent: () => false,
        }),
      });
    }
    if (typeof window.ResizeObserver !== "function") {
      window.ResizeObserver = class {
        observe() {}
        unobserve() {}
        disconnect() {}
      };
    }
  });

  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    vi.clearAllMocks();
    resetFakeBridge();
    commandFakes.openDocument.mockResolvedValue({
      status: "ok",
      data: { path: DOC_A, page_count: 1 },
    });
    commandFakes.pageIsImageCmd.mockResolvedValue({ status: "ok", data: false });
    commandFakes.sessionSave.mockResolvedValue({ status: "ok", data: null });
    commandFakes.compareVisualCmd.mockResolvedValue({ status: "ok", data: { pages: [] } });
    const side = { has_text: true, picture_pages: [] };
    const noDifference = { pages: [], left: side, right: side };
    commandFakes.compareTextCmd.mockResolvedValue({ status: "ok", data: noDifference });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useWorkspace.setState({ activeTool: "edit", activePage: 0, zoomByDoc: {} });
    localStorage.setItem("onboarded", "1");
  });

  it("opens compare from the toolbar with the active document on the left", async () => {
    const user = userEvent.setup();
    const { router } = renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}`);

    await user.click(await screen.findByRole("button", { name: "Porovnať" }));

    const panel = await screen.findByRole("region", { name: "Porovnanie dokumentov" });
    expect(within(panel).getByText("a.pdf")).toBeInTheDocument();
    expect(within(panel).getByText("Vyberte druhý dokument na porovnanie")).toBeInTheDocument();
    await waitFor(() => expect(router.state.location.search.tool).toBe("compare"));
  });

  it("sets the right document when the user chooses a file", async () => {
    addDocument(DOC_A);
    fakeBridge.pickPaths.mockResolvedValue([DOC_B]);
    const user = userEvent.setup();
    renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`);

    const panel = await screen.findByRole("region", { name: "Porovnanie dokumentov" });
    await user.click(within(panel).getByRole("button", { name: "Vybrať súbor" }));

    expect(fakeBridge.pickPaths).toHaveBeenCalledWith({
      multiple: false,
      directory: false,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    const viewer = await screen.findByRole("region", { name: "Dokumenty vedľa seba" });
    expect(within(viewer).getByText("a.pdf")).toBeInTheDocument();
    expect(within(viewer).getByText("b.pdf")).toBeInTheDocument();
  });

  it("sets the right document when the user chooses another open tab", async () => {
    addDocument(DOC_B);
    addDocument(DOC_A);
    const user = userEvent.setup();
    renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`);

    const panel = await screen.findByRole("region", { name: "Porovnanie dokumentov" });
    await user.click(within(panel).getByRole("button", { name: "Vybrať otvorenú kartu" }));
    await user.click(within(panel).getByRole("button", { name: "b.pdf" }));

    const viewer = await screen.findByRole("region", { name: "Dokumenty vedľa seba" });
    expect(within(viewer).getByText("a.pdf")).toBeInTheDocument();
    expect(within(viewer).getByText("b.pdf")).toBeInTheDocument();
  });

  // Plan 177 A1, fix round 1, finding 4: after a save as, a tab shows its
  // saved file, so Compare takes that file for the tab, on both sides.
  it("compares the shown files of the open tabs after a save as", async () => {
    const savedA = "A:\\docs\\a.saved.pdf";
    const savedB = "A:\\docs\\b.saved.pdf";
    addDocument(DOC_B);
    addDocument(DOC_A);
    useDocuments.getState().setSavedPath(DOC_A, savedA);
    useDocuments.getState().setSavedPath(DOC_B, savedB);
    const user = userEvent.setup();
    renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`);

    const panel = await screen.findByRole("region", { name: "Porovnanie dokumentov" });
    await user.click(within(panel).getByRole("button", { name: "Vybrať otvorenú kartu" }));
    await user.click(within(panel).getByRole("button", { name: "b.saved.pdf" }));

    const viewer = await screen.findByRole("region", { name: "Dokumenty vedľa seba" });
    expect(within(viewer).getByText("a.saved.pdf")).toBeInTheDocument();
    expect(within(viewer).getByText("b.saved.pdf")).toBeInTheDocument();
  });

  // Plan 177 A1, fix round 2, finding 2: a result is for the bytes that the
  // two files had when the comparison started. After a save over one of
  // them the result is old, so the panel hides it and says why.
  // Input: one changed page (25 %), then a save over the left document.
  // Expected: the result row goes away and the note shows.
  // Plan 177 A1, fix round 2, finding 3: another program holds a compared
  // file open, so the comparison cannot read it. The panel names the cause in
  // the user's language. Before the fix it showed the raw error value,
  // {"key":"io_error","data":{"detail":"file_locked"}}.
  it.each([
    {
      language: "en-GB",
      panelName: "Document comparison",
      pickFile: "Choose file",
      run: "Run comparison",
      locked: "The file is open in another program. Close it there, then try again.",
    },
    {
      language: "sk",
      panelName: "Porovnanie dokumentov",
      pickFile: "Vybrať súbor",
      run: "Spustiť porovnanie",
      locked: "Súbor je otvorený v inom programe. Zatvorte ho tam a skúste to znova.",
    },
  ])("names a lock on a compared file ($language)", async (text) => {
    await i18n.changeLanguage(text.language);
    addDocument(DOC_A);
    fakeBridge.pickPaths.mockResolvedValue([DOC_B]);
    commandFakes.compareVisualCmd.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    const user = userEvent.setup();
    renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`);
    const panel = await screen.findByRole("region", { name: text.panelName });
    await user.click(within(panel).getByRole("button", { name: text.pickFile }));

    await user.click(await within(panel).findByRole("button", { name: text.run }));

    expect(await within(panel).findByText(text.locked)).toBeInTheDocument();
  });

  it("hides the result of a comparison after a save over a compared document", async () => {
    addDocument(DOC_A);
    fakeBridge.pickPaths.mockResolvedValue([DOC_B]);
    commandFakes.compareVisualCmd.mockResolvedValue({
      status: "ok",
      data: { pages: [{ page_index: 0, diff_image: "diff-0.png", changed_pixel_ratio: 0.25 }] },
    });
    const user = userEvent.setup();
    renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`);
    const panel = await screen.findByRole("region", { name: "Porovnanie dokumentov" });
    await user.click(within(panel).getByRole("button", { name: "Vybrať súbor" }));
    await user.click(await within(panel).findByRole("button", { name: "Spustiť porovnanie" }));
    await within(panel).findByText("Strana 1: zmena 25,0 %");

    act(() => useDocuments.getState().setSavedPath(DOC_A, DOC_A));

    expect(within(panel).queryByText("Strana 1: zmena 25,0 %")).not.toBeInTheDocument();
    expect(
      within(panel).getByText("Po spustení tohto porovnania sa uložil dokument. Spustite porovnanie znova."),
    ).toBeInTheDocument();
    const viewer = screen.getByRole("region", { name: "Dokumenty vedľa seba" });
    expect(within(viewer).queryByText("Zmena 25,0 %")).not.toBeInTheDocument();
  });

  // Input: a save over the left document while the comparison runs; the
  // result comes after the save. Expected: the result is not shown, because
  // it can be for the old bytes; the note shows.
  it("C5: does not show a result that comes after a save over a compared document", async () => {
    addDocument(DOC_A);
    fakeBridge.pickPaths.mockResolvedValue([DOC_B]);
    let finish: (value: unknown) => void = () => {};
    commandFakes.compareVisualCmd.mockReturnValue(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    const user = userEvent.setup();
    renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`);
    const panel = await screen.findByRole("region", { name: "Porovnanie dokumentov" });
    await user.click(within(panel).getByRole("button", { name: "Vybrať súbor" }));
    await user.click(await within(panel).findByRole("button", { name: "Spustiť porovnanie" }));

    act(() => useDocuments.getState().setSavedPath(DOC_A, DOC_A));
    await act(async () =>
      finish({
        status: "ok",
        data: { pages: [{ page_index: 0, diff_image: "diff-0.png", changed_pixel_ratio: 0.25 }] },
      }),
    );

    expect(
      await within(panel).findByText(
        "Po spustení tohto porovnania sa uložil dokument. Spustite porovnanie znova.",
      ),
    ).toBeInTheDocument();
    expect(within(panel).queryByText("Strana 1: zmena 25,0 %")).not.toBeInTheDocument();
  });

  // Plan 177 A6, controller call 29. Input: a comparison that waits, then a
  // click on Cancel. Expected: Cancel names the job of the comparison, and a
  // stopped comparison gives neither a result nor an error.
  it.each([
    { mode: "Obraz", command: commandFakes.compareVisualCmd },
    { mode: "Text", command: commandFakes.compareTextCmd },
  ])("Cancel stops the comparison ($mode)", async ({ mode, command }) => {
    addDocument(DOC_A);
    fakeBridge.pickPaths.mockResolvedValue([DOC_B]);
    let stop: (value: unknown) => void = () => {};
    command.mockReturnValue(
      new Promise((resolve) => {
        stop = resolve;
      }),
    );
    commandFakes.cancelJob.mockImplementation(async () => {
      stop({ status: "error", error: { key: "cancelled" } });
      return { status: "ok", data: null };
    });
    const user = userEvent.setup();
    renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`);
    const panel = await screen.findByRole("region", { name: "Porovnanie dokumentov" });
    await user.click(within(panel).getByRole("button", { name: "Vybrať súbor" }));
    await user.click(await within(panel).findByRole("radio", { name: mode }));
    await user.click(within(panel).getByRole("button", { name: "Spustiť porovnanie" }));

    await user.click(await within(panel).findByRole("button", { name: "Zrušiť" }));

    expect(await within(panel).findByRole("button", { name: "Spustiť porovnanie" })).toHaveFocus();
    const { job_id } = command.mock.calls[0][0] as { job_id: string };
    expect(commandFakes.cancelJob).toHaveBeenCalledExactlyOnceWith(job_id);
    expect(within(panel).queryByRole("alert")).not.toBeInTheDocument();
    expect(within(panel).queryByText("Prebieha porovnávanie…")).not.toBeInTheDocument();
  });

  it("shows the second-document empty state with file and open-tab actions", async () => {
    addDocument(DOC_B);
    addDocument(DOC_A);
    renderWorkspace(`/workspace/${encodeURIComponent(DOC_A)}?tool=compare`);

    const panel = await screen.findByRole("region", { name: "Porovnanie dokumentov" });
    expect(within(panel).getByText("Vyberte druhý dokument na porovnanie")).toBeInTheDocument();
    expect(within(panel).getByRole("button", { name: "Vybrať súbor" })).toBeEnabled();
    expect(within(panel).getByRole("button", { name: "Vybrať otvorenú kartu" })).toBeEnabled();
  });
});
