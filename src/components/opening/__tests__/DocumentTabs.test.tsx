// Plan 050 task D2-UX-2 (R3): closing a tab with unsaved work asks first.
//
// Renders `DocumentTabs` alone under a minimal router (not the app's real
// route tree / `Layout`): the real tree drags in the workspace route's
// pdf.js dependency and the projects screen's live Tauri calls, neither of
// which this test needs - it only exercises tab close + the close guard.
import { describe, it, expect, vi, beforeEach } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import i18n from "@/i18n";
import "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { DocumentTabs } from "../DocumentTabs";

const DOC_A = "A:\\docs\\a.pdf";
const DOC_B = "A:\\docs\\b.pdf";

const NOTE: Annotation = {
  type: "note",
  page: 0,
  x: 0,
  y: 0,
  contents: "hi",
  icon: "comment",
  color: [0, 0, 0],
};

const signatureState = vi.hoisted(() => vi.fn());
vi.mock("@/bindings", () => ({ commands: { signatureState } }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const rootRoute = createRootRoute({ component: () => <DocumentTabs /> });
const projectsRoute = createRoute({ getParentRoute: () => rootRoute, path: "/projects", component: () => null });
const workspaceRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/workspace/$docId",
  component: () => null,
});
const homeRoute = createRoute({ getParentRoute: () => rootRoute, path: "/", component: () => null });
const routeTree = rootRoute.addChildren([homeRoute, projectsRoute, workspaceRoute]);

function renderTabs(initialPath = "/projects") {
  const router = createRouter({
    routeTree,
    history: createMemoryHistory({ initialEntries: [initialPath] }),
  });
  render(<RouterProvider router={router as never} />);
  return router;
}

beforeEach(() => {
  signatureState.mockReset().mockResolvedValue({ status: "ok", data: null });
});

describe("DocumentTabs close guard", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useCloseGuard.setState({ pending: null });
  });

  it("closes a clean tab immediately, without opening the guard", async () => {
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
    const user = userEvent.setup();
    renderTabs();

    await user.click(await screen.findByRole("button", { name: "Zavrieť a.pdf" }));

    expect(useCloseGuard.getState().pending).toBeNull();
    expect(useDocuments.getState().documents.has(DOC_A)).toBe(false);
  });

  it("opens the guard, scoped to that document, for a tab with a pending annotation", async () => {
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
    useAnnotations.getState().add(DOC_A, NOTE);
    const user = userEvent.setup();
    renderTabs();

    await user.click(await screen.findByRole("button", { name: "Zavrieť a.pdf" }));

    const pending = useCloseGuard.getState().pending;
    expect(pending).toEqual(expect.objectContaining({ reason: "tab", docIds: [DOC_A] }));
    // The tab itself must still be open: the guard, not the click, decides.
    expect(useDocuments.getState().documents.has(DOC_A)).toBe(true);
  });

  it("removes only the requested tab once the guard answers proceed", async () => {
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
    useDocuments.getState().add({ id: DOC_B, path: DOC_B, pageCount: 1, dirty: false });
    useAnnotations.getState().add(DOC_A, NOTE);
    const user = userEvent.setup();
    renderTabs();

    await user.click(await screen.findByRole("button", { name: "Zavrieť a.pdf" }));

    const pending = useCloseGuard.getState().pending;
    expect(pending?.reason).toBe("tab");
    act(() => pending?.answer("proceed"));

    await waitFor(() => expect(useDocuments.getState().documents.has(DOC_A)).toBe(false));
    expect(useDocuments.getState().documents.has(DOC_B)).toBe(true);
  });

  it("keeps the tab when the guard answers cancel", async () => {
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
    useAnnotations.getState().add(DOC_A, NOTE);
    const user = userEvent.setup();
    renderTabs();

    await user.click(await screen.findByRole("button", { name: "Zavrieť a.pdf" }));
    act(() => useCloseGuard.getState().dismiss());

    expect(useCloseGuard.getState().pending).toBeNull();
    expect(useDocuments.getState().documents.has(DOC_A)).toBe(true);
  });

  it("shows the unsaved-changes dot for a document with a pending annotation", async () => {
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
    useAnnotations.getState().add(DOC_A, NOTE);
    renderTabs();

    expect(await screen.findByLabelText("Neuložené zmeny")).toBeInTheDocument();
  });

  it("does not show the dot for a clean document", async () => {
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
    renderTabs();

    await screen.findByRole("button", { name: "Zavrieť a.pdf" });
    expect(screen.queryByLabelText("Neuložené zmeny")).toBeNull();
  });
});

// Oracle: plan 177 A6, controller call 11. The top bar marks Home on a tool
// page, so a marked document tab there would name a second place.
describe("DocumentTabs mark", () => {
  const marked = () =>
    screen
      .getAllByRole("button")
      .filter((button) => button.getAttribute("aria-current") === "page")
      .map((button) => button.textContent);

  beforeEach(() => {
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
  });

  it("is on the active document in the workspace", async () => {
    renderTabs(`/workspace/${encodeURIComponent(DOC_A)}`);
    await screen.findByText("a.pdf");
    expect(marked()).toEqual(["a.pdf"]);
  });

  it("is on no document on another page", async () => {
    renderTabs("/projects");
    await screen.findByText("a.pdf");
    expect(marked()).toEqual([]);
    expect(screen.getByText("a.pdf").closest("div")).not.toHaveClass("font-bold");
  });
});

// Oracle: plan 177 A6, controller call 18: an unsaved change is a dot, the
// active tab is bold text and fill, and neither changes the place of a thing.
describe("DocumentTabs states", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
  });

  it("the dot of an unsaved change has its place before the change", async () => {
    renderTabs(`/workspace/${encodeURIComponent(DOC_A)}`);
    const tab = await screen.findByRole("button", { name: "a.pdf" });
    const places = () => Array.from(tab.children, (child) => child.tagName);
    const slot = tab.querySelector("[data-tab-dot]");
    const before = places();
    expect(slot).toHaveClass("h-2", "w-2", "shrink-0", "rounded-full");

    act(() => useDocuments.getState().markDirty(DOC_A, true));

    expect(tab).toHaveAccessibleName("a.pdf Unsaved changes");
    expect(tab.querySelector("[data-tab-dot]")).toBe(slot);
    expect(places()).toEqual(before);
    expect(slot).toHaveClass("h-2", "w-2", "bg-[var(--color-text)]");
  });

  it("the active tab is bold with a fill, in a place wide enough for bold", async () => {
    useDocuments.getState().add({ id: DOC_B, path: DOC_B, pageCount: 1, dirty: false });
    renderTabs(`/workspace/${encodeURIComponent(DOC_B)}`);
    const active = await screen.findByRole("button", { name: "b.pdf" });
    const other = screen.getByRole("button", { name: "a.pdf" });
    expect(active.parentElement).toHaveClass("font-bold", "bg-[var(--color-surface-selected)]");
    expect(other.parentElement).not.toHaveClass("font-bold");
    // Each name holds the width of its bold form.
    for (const [tab, name] of [[active, "b.pdf"], [other, "a.pdf"]] as const) {
      const held = tab.querySelector(`[data-label="${name}"]`);
      expect(held).toHaveClass("after:font-bold", "after:invisible", "after:h-0");
    }
  });

  // jsdom has no layout, so the call that brings a tab into view is the check.
  it("brings the active tab into view again when the signature text takes room", async () => {
    let answerLate = (_: unknown) => {};
    signatureState.mockImplementation(() => new Promise((resolve) => (answerLate = resolve)));
    const scrolled: (string | null)[] = [];
    Element.prototype.scrollIntoView = function (this: Element) {
      scrolled.push(this.textContent);
    };
    renderTabs(`/workspace/${encodeURIComponent(DOC_A)}`);
    await screen.findByRole("button", { name: "a.pdf" });
    expect(scrolled).toEqual(["a.pdf"]);
    await act(async () => answerLate({ status: "ok", data: "unchanged" }));
    expect(scrolled).toEqual(["a.pdf", "a.pdf"]);
    Reflect.deleteProperty(Element.prototype, "scrollIntoView");
  });

  it("goes to Home after the last tab closes", async () => {
    const router = renderTabs(`/workspace/${encodeURIComponent(DOC_A)}`);
    await userEvent.click(await screen.findByRole("button", { name: "Close a.pdf" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/"));
  });
});
