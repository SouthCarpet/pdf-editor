// Plan 177 A3 P3: Ctrl+O opens, Ctrl+W closes the tab the way its X does,
// and a tool key goes where the tile of the tool goes. Oracle: sub-plan A3
// controller call 9 and the brief (Ctrl+W asks about unsaved work, and with
// no open document it does nothing).
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import i18n from "@/i18n";
import { useAnnotations } from "@/stores/annotationsStore";
import { useAppStore } from "@/stores/appStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { useDocuments } from "@/stores/documentStore";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { OpenFilesProvider } from "../OpenFilesProvider";
import { DocumentCommandKeys } from "../DocumentCommandKeys";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({ commands: {} }));

const DOC_A = "A:\\docs\\a.pdf";

const rootRoute = createRootRoute({
  component: () => (
    <OpenFilesProvider>
      <DocumentCommandKeys />
      <input data-testid="field" />
    </OpenFilesProvider>
  ),
});
const paths = ["/", "/projects", "/tools/merge", "/workspace/$docId"];
const routeTree = rootRoute.addChildren(
  paths.map((path) => createRoute({ getParentRoute: () => rootRoute, path, component: () => null })),
);

async function renderKeys() {
  const router = createRouter({ routeTree, history: createMemoryHistory({ initialEntries: ["/"] }) });
  render(<RouterProvider router={router as never} />);
  await screen.findByTestId("field");
  return router;
}

const open = (dirty = false) =>
  useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty });
const isOpen = () => useDocuments.getState().documents.has(DOC_A);
/** `true` when the app left the key to the webview. */
const press = (key: string, init: KeyboardEventInit = {}, target: Element | Window = window) =>
  fireEvent.keyDown(target, { key, ctrlKey: true, ...init });

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  resetFakeBridge();
  localStorage.clear();
  useAppStore.setState({ shortcuts: {} });
  useAnnotations.setState({ byDoc: {} });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useCloseGuard.setState({ pending: null });
});

describe("Ctrl+W", () => {
  it("closes a tab with no unsaved work, also from a text field", async () => {
    open();
    await renderKeys();
    expect(press("w", {}, screen.getByTestId("field"))).toBe(false);
    await waitFor(() => expect(isOpen()).toBe(false));
  });

  it("asks before it closes a tab with unsaved work, and Cancel keeps it", async () => {
    open(true);
    await renderKeys();
    press("w");
    expect(useCloseGuard.getState().pending).toMatchObject({ reason: "tab", docIds: [DOC_A] });
    expect(isOpen()).toBe(true);
    await act(async () => useCloseGuard.getState().dismiss());
    expect(isOpen()).toBe(true);
  });

  it("closes the tab when the question is answered with proceed", async () => {
    open(true);
    await renderKeys();
    press("w");
    await act(async () => useCloseGuard.getState().pending!.answer("proceed"));
    expect(isOpen()).toBe(false);
  });

  it("does nothing with no open document, and keeps the key from the webview", async () => {
    const router = await renderKeys();
    expect(press("w")).toBe(false);
    expect(useCloseGuard.getState().pending).toBeNull();
    expect(router.state.location.pathname).toBe("/");
  });

  it("closes one tab for a held key", async () => {
    open();
    await renderKeys();
    press("w", { repeat: true });
    expect(isOpen()).toBe(true);
  });

  it("does nothing under an open dialog", async () => {
    open();
    await renderKeys();
    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.appendChild(dialog);
    press("w");
    press("o");
    dialog.remove();
    expect(isOpen()).toBe(true);
    expect(fakeBridge.pickPaths).not.toHaveBeenCalled();
  });
});

describe("Ctrl+O and the tool keys", () => {
  it("opens the file dialog of the app", async () => {
    await renderKeys();
    press("o");
    await waitFor(() => expect(fakeBridge.pickPaths).toHaveBeenCalledTimes(1));
  });

  it("uses the new key of the user and not the old one", async () => {
    useAppStore.setState({ shortcuts: { open: { key: "j", ctrl: true, shift: false } } });
    await renderKeys();
    press("o");
    expect(fakeBridge.pickPaths).not.toHaveBeenCalled();
    press("j");
    await waitFor(() => expect(fakeBridge.pickPaths).toHaveBeenCalledTimes(1));
  });

  it("opens the tool that the user gave a key", async () => {
    useAppStore.setState({ shortcuts: { "tool-merge": { key: "m", ctrl: true, shift: false } } });
    const router = await renderKeys();
    press("m");
    await waitFor(() => expect(router.state.location.pathname).toBe("/tools/merge"));
  });
});
