// Plan 060 task T1 (R2/R3/R4): the global Save / Save as / Convert row and
// the zoom indicator. The Tauri layer is mocked the same way
// `WorkspaceRoute.updateDepth.test.tsx` does it; navigation uses the
// minimal-router harness from `ToolTile.test.tsx` since these buttons only
// need a valid `href`, not a real destination screen.
import { describe, it, expect, beforeEach, vi } from "vitest";
import { act, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import i18n from "@/i18n";
import { OpenFilesContext, unavailableOpening } from "@/components/opening/openFilesContext";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace, ZOOM_DEFAULT } from "@/stores/workspaceStore";
import { historyStore } from "@/stores/historyStore";
import { WorkspaceTopBar } from "../WorkspaceTopBar";
import { Toaster } from "@/components/ui/toaster";
import { useToast } from "@/components/ui/toast";
import { requestWorkspacePrint } from "../printRequest";

const DOC_A = "A:\\docs\\a.pdf";
const OUTPUT_PATH = "A:\\docs\\a.annotated.pdf";

const NOTE: Annotation = {
  type: "note",
  page: 0,
  x: 0,
  y: 0,
  contents: "hi",
  icon: "comment",
  color: [0, 0, 0],
};

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const commandFakes = vi.hoisted(() => ({
  applyAnnotationsCmd: vi.fn(),
  autosaveDelete: vi.fn(),
  cancelJob: vi.fn().mockResolvedValue({ status: "ok", data: null }),
  readFormFieldsCmd: vi.fn().mockResolvedValue({ status: "ok", data: [] }),
  workFilePath: vi.fn(),
  saveDocument: vi.fn(),
  deleteWorkFiles: vi.fn(),
}));
const WORK = "C:\\Users\\me\\AppData\\Roaming\\PdfEditor\\data\\work\\annotations.pdf";
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";

function renderWithRouter(node: React.ReactNode) {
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
  return render(<><RouterProvider router={router} /><Toaster /></>);
}

/** The toasts live in a module store that outlives a test. A closed toast
 * is not rendered, so a text check never passes on the toast of an earlier
 * test. */
function closeToastsOfEarlierTests() {
  const { result } = renderHook(() => useToast());
  act(() => result.current.dismiss());
}

describe("WorkspaceTopBar", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    vi.clearAllMocks();
    resetFakeBridge();
    commandFakes.applyAnnotationsCmd.mockReset();
    commandFakes.applyAnnotationsCmd.mockResolvedValue({ status: "ok", data: [] });
    commandFakes.autosaveDelete.mockReset();
    commandFakes.autosaveDelete.mockResolvedValue({ status: "ok", data: null });
    commandFakes.workFilePath.mockResolvedValue({ status: "ok", data: WORK });
    commandFakes.saveDocument.mockResolvedValue({ status: "ok", data: null });
    commandFakes.deleteWorkFiles.mockResolvedValue({ status: "ok", data: null });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
    useWorkspace.setState({
      activeTool: "edit",
      zoomByDoc: {},
      zoomModeByDoc: {},
      bookModeByDoc: {},
    });
    historyStore.setState({ byDoc: {} });
    closeToastsOfEarlierTests();
  });

  it("renders the workspace tool row and the zoom indicator at 100% by default", async () => {
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);
    expect(await screen.findByRole("button", { name: "Upraviť" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Zoradiť" })).toBeInTheDocument();
    expect(screen.getByText(`${ZOOM_DEFAULT * 100}%`)).toBeInTheDocument();
  });

  // Oracle: K4 R24 and 119-K5 finding 6. Workspace labels use a muted,
  // regular-weight role so the document page remains the lead element.
  it("uses muted regular labels for toolbar buttons and the Convert link", async () => {
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);
    const edit = await screen.findByRole("button", { name: "Upraviť" });
    expect(edit.parentElement).toHaveClass("[&_button]:font-normal", "[&_button]:text-[var(--color-text-muted)]");
    expect(edit.className).not.toContain("aria-pressed:font-bold");
    expect(screen.getByRole("link", { name: "Konvertovať" })).toHaveClass("font-normal", "text-[var(--color-text-muted)]");
  });

  it("disables Save and Save as when the document has nothing pending", async () => {
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);
    expect(await screen.findByRole("button", { name: "Uložiť" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Uložiť ako" })).toBeDisabled();
  });

  // Plan 177 A3 P4: the file holds all the work, but "Save As" can still
  // write it into another file.
  it("after a timed save Save is off and Save as is on", async () => {
    const stamp = { size_bytes: 1, modified_ms: 1 };
    useDocuments.getState().setSavedPath(DOC_A, OUTPUT_PATH, stamp);
    useAnnotations.getState().add(DOC_A, NOTE);
    const base = { path: "W:\\base.pdf", stamp, source_stamp: stamp };
    useDocuments.getState().startTimedSave(DOC_A, base);
    useDocuments.getState().finishTimedSave(DOC_A, {
      basePath: base.path,
      written: {
        annotations: useAnnotations.getState().byDoc[DOC_A],
        formValues: null,
        refs: [null],
      },
      savedAt: 1,
      stamp,
    });
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    expect(await screen.findByRole("button", { name: "Uložiť" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Uložiť ako" })).toBeEnabled();
  });

  it("disables history buttons when empty and enables redo after undo", async () => {
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);
    expect(await screen.findByRole("button", { name: "Späť" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Znova" })).toBeDisabled();

    useAnnotations.getState().add(DOC_A, NOTE);
    const undo = await screen.findByRole("button", { name: "Späť" });
    expect(undo).toBeEnabled();
    expect(undo).toHaveAttribute("title", "Späť: pridanie");

    await user.click(undo);
    expect(await screen.findByRole("button", { name: "Znova" })).toBeEnabled();
  });

  it("Uložiť saves pending work through the shared save flow and clears it", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    const saveButton = await screen.findByRole("button", { name: "Uložiť" });
    expect(saveButton).toBeEnabled();
    await user.click(saveButton);

    await waitFor(() => expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledTimes(1));
    expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledWith(
      expect.objectContaining({ input: DOC_A, output: WORK }),
    );
    expect(commandFakes.saveDocument).toHaveBeenCalledWith(WORK, OUTPUT_PATH, null);
    await waitFor(() => expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(0));
  });

  // Fix round 2, finding 3: the save reads the shown file again to put the
  // annotations into it. Another program holds that file open, so the read
  // fails with the cause `file_locked`. The toast names the cause in the
  // user's language, nothing is written, and the pending annotation stays.
  it.each([
    {
      language: "en-GB",
      save: "Save",
      failed: "PDF not saved.",
      locked: "The file is open in another program. Close it there, then try again.",
    },
    {
      language: "sk",
      save: "Uložiť",
      failed: "PDF sa neuložilo.",
      locked: "Súbor je otvorený v inom programe. Zatvorte ho tam a skúste to znova.",
    },
  ])("a lock on the shown file during Save shows its cause ($language)", async (text) => {
    await i18n.changeLanguage(text.language);
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    commandFakes.applyAnnotationsCmd.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    await user.click(await screen.findByRole("button", { name: text.save }));

    expect(await screen.findByText(text.locked)).toBeInTheDocument();
    expect(screen.getByText(text.failed)).toBeInTheDocument();
    expect(commandFakes.saveDocument).not.toHaveBeenCalled();
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(1);
  });

  // Fix round 1, finding 6: a failed toolbar Save says why, in the user's
  // language, and the pending work stays.
  it("a failed Uložiť shows the translated cause of the failure", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    commandFakes.saveDocument.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    commandFakes.applyAnnotationsCmd.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    await user.click(await screen.findByRole("button", { name: "Uložiť" }));

    expect(await screen.findByText(i18n.t("errors:file_locked"))).toBeInTheDocument();
    expect(screen.getByText(i18n.t("workspace:save_toast.failed"))).toBeInTheDocument();
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(1);
  });

  it("Uložiť ako always opens the path dialog", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    await user.click(await screen.findByRole("button", { name: "Uložiť ako" }));

    await waitFor(() => expect(fakeBridge.pickSavePath).toHaveBeenCalledTimes(1));
  });

  it("places Tlačiť after Uložiť ako and before Konvertovať and opens pre-flight", async () => {
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    const saveAs = await screen.findByRole("button", { name: "Uložiť ako" });
    const print = screen.getByRole("button", { name: "Tlačiť" });
    const convert = screen.getByRole("link", { name: "Konvertovať" });
    expect(saveAs.compareDocumentPosition(print) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(print.compareDocumentPosition(convert) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    await user.click(print);
    expect(await screen.findByRole("heading", { name: "Tlač" })).toBeInTheDocument();
  });

  it("disables Tlačiť when there is no open document", async () => {
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    expect(await screen.findByRole("button", { name: "Tlačiť" })).toBeDisabled();
  });

  it("shows a muted status when Ctrl+P is requested without an open document", async () => {
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);
    await screen.findByRole("button", { name: "Tlačiť" });

    act(() => requestWorkspacePrint(DOC_A));

    expect(
      await screen.findByText("Najskôr otvorte dokument.", {
        selector: 'span[role="status"]',
      }),
    ).toBeInTheDocument();
  });

  it("the successful-save toast reveals the saved path in Explorer", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    await user.click(await screen.findByRole("button", { name: "Uložiť" }));
    const [revealAction] = await screen.findAllByRole("button", { name: "Zobraziť v priečinku" });
    fireEvent.click(revealAction);

    expect(fakeBridge.revealSavedFile).toHaveBeenCalledWith(OUTPUT_PATH);
  });

  it("the toast says that the file is gone when Explorer does not find it", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    fakeBridge.revealSavedFile.mockRejectedValue(new Error("not found"));
    const sayNotFound = vi.fn();
    renderWithRouter(
      <OpenFilesContext.Provider value={{ ...unavailableOpening, sayNotFound }}>
        <WorkspaceTopBar path={DOC_A} />
      </OpenFilesContext.Provider>,
    );

    await userEvent.click(await screen.findByRole("button", { name: "Uložiť" }));
    const [revealAction] = await screen.findAllByRole("button", { name: "Zobraziť v priečinku" });
    fireEvent.click(revealAction);

    await waitFor(() => expect(sayNotFound).toHaveBeenCalledWith(OUTPUT_PATH));
  });

  it("the zoom buttons step the displayed percentage up and down", async () => {
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    await user.click(await screen.findByRole("button", { name: "Priblížiť" }));
    expect(await screen.findByText("110%")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Oddialiť" }));
    await user.click(screen.getByRole("button", { name: "Oddialiť" }));
    expect(await screen.findByText("90%")).toBeInTheDocument();
  });

  it("clicking the zoom percentage resets it to 100%", async () => {
    useWorkspace.getState().setZoom(DOC_A, 2.5);
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    await user.click(await screen.findByText("250%"));

    expect(await screen.findByText("100%")).toBeInTheDocument();
  });

  // Oracle: T3.1 R1 defines a one-based editable page box with a text total.
  it("submits the editable page number on Enter", async () => {
    const onSelectPage = vi.fn();
    const user = userEvent.setup();
    renderWithRouter(
      <WorkspaceTopBar
        path={DOC_A}
        pageCount={12}
        activePage={2}
        onSelectPage={onSelectPage}
      />,
    );
    const input = await screen.findByRole("textbox", { name: "Číslo strany" });
    expect(input).toHaveValue("3");
    expect(screen.getByText("12")).toBeInTheDocument();
    await user.clear(input);
    await user.type(input, "8{Enter}");
    expect(onSelectPage).toHaveBeenCalledWith(7);
  });

  it("selects fit-width from the zoom mode menu", async () => {
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);
    await user.click(await screen.findByRole("button", { name: "Režim mierky" }));
    await user.click(screen.getByRole("menuitem", { name: "Na šírku" }));
    expect(useWorkspace.getState().getZoomMode(DOC_A)).toBe("fit-width");
  });

  it("toggles Dvojstrana immediately before the zoom controls", async () => {
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} pageCount={12} />);

    const toggle = await screen.findByRole("button", { name: "Dvojstrana" });
    const zoomOut = screen.getByRole("button", { name: "Oddialiť" });
    expect(toggle.compareDocumentPosition(zoomOut) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(toggle).toHaveAttribute("aria-pressed", "false");

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-pressed", "true");
    expect(useWorkspace.getState().bookModeByDoc[DOC_A]).toBe(true);
  });

  it("disables Dvojstrana for a one-page document", async () => {
    renderWithRouter(<WorkspaceTopBar path={DOC_A} pageCount={1} />);
    expect(await screen.findByRole("button", { name: "Dvojstrana" })).toBeDisabled();
  });

  it("links Konvertovať to the Convert tool with the active document", async () => {
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);
    const link = await screen.findByRole("link", { name: "Konvertovať" });
    expect(link.getAttribute("href")).toMatch(/^\/tools\/convert\?direction=export&/);
    expect(decodeURIComponent(link.getAttribute("href") ?? "")).toContain(DOC_A);
  });

  // Plan 177 A1, fix round 1, finding 4: after a save as, the tab shows the
  // saved file, so Convert opens with that file.
  it("links Konvertovať to the shown file after a save as", async () => {
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);
    act(() => useDocuments.getState().setSavedPath(DOC_A, OUTPUT_PATH));

    const link = await screen.findByRole("link", { name: "Konvertovať" });
    await waitFor(() =>
      expect(decodeURIComponent(link.getAttribute("href") ?? "")).toContain(OUTPUT_PATH),
    );
  });

  it("the overflow menu lists the other document-level tools", async () => {
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    await user.click(await screen.findByRole("button", { name: /Ďalšie nástroje/ }));

    expect(await screen.findByRole("menuitem", { name: "Skomprimovať" })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: "Zlúčiť" })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: "Rozdeliť" })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: "Optimalizovať" })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: "Odomknúť" })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: /Klávesové skratky/ })).toBeInTheDocument();
  });

  // Plan 177 A5, controller call 13: "Save to send" of the open document.
  it("opens Save to send from the overflow menu, with the keyboard", async () => {
    commandFakes.workFilePath.mockResolvedValue({
      status: "error",
      error: { key: "internal", data: { detail: "no work folder" } },
    });
    const user = userEvent.setup();
    renderWithRouter(<WorkspaceTopBar path={DOC_A} />);

    (await screen.findByRole("button", { name: /Ďalšie nástroje/ })).focus();
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("menuitem", { name: "Uložiť na odoslanie…" })).toHaveFocus();
    await user.keyboard("{Enter}");

    expect(await screen.findByRole("dialog", { name: "Uložiť na odoslanie" })).toBeVisible();
  });

  it("offers no Save to send when no document is open", async () => {
    const user = userEvent.setup();
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    renderWithRouter(<WorkspaceTopBar path="" />);
    await user.click(await screen.findByRole("button", { name: /Ďalšie nástroje/ }));
    expect(await screen.findByRole("menuitem", { name: "Uložiť na odoslanie…" })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
  });

  // Plan 177 A6, call 19: the grid of Organize has cards of one size.
  it("offers no zoom and no Book view while Organize shows its grid", async () => {
    useWorkspace.setState({ activeTool: "organize" });
    renderWithRouter(<WorkspaceTopBar path={DOC_A} pageCount={12} activePage={0} />);
    const names = ["Priblížiť", "Oddialiť", "100%", "Režim mierky", "Dvojstrana"];
    const button = (name: string) => screen.getByRole("button", { name });
    await screen.findByRole("button", { name: names[0] });
    for (const name of names) expect(button(name), name).toBeDisabled();
    act(() => useWorkspace.setState({ activeTool: "edit" }));
    for (const name of names) expect(button(name), name).toBeEnabled();
  });

  it("opens keyboard shortcuts from the overflow menu", async () => {
    const onOpenShortcuts = vi.fn();
    const user = userEvent.setup();
    renderWithRouter(
      <WorkspaceTopBar path={DOC_A} onOpenShortcuts={onOpenShortcuts} />,
    );

    await user.click(await screen.findByRole("button", { name: /Ďalšie nástroje/ }));
    // Plan 177 A6, call 21: the name and its key are two words.
    await user.click(screen.getByRole("menuitem", { name: "Klávesové skratky Shift+?" }));

    expect(onOpenShortcuts).toHaveBeenCalledTimes(1);
  });
});
