// Plan 177 A5, controller call 29, and A6, call 17: what the app says about
// the signature of the document on screen, at the right end of the row of the
// document tabs. Oracle: the two calls and their briefs (four answers, a short
// text and the full sentence, it moves nothing when it comes late, no answer
// about another file).
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SignatureState } from "@/bindings";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";

const signatureState = vi.hoisted(() => vi.fn());
vi.mock("@/bindings", () => ({ commands: { signatureState } }));

import { DocumentTabs } from "../DocumentTabs";

const CONTRACT = "A:\\docs\\contract.pdf";
const OTHER = "A:\\docs\\other.pdf";
const COPY = "A:\\docs\\copy.pdf";

const answer = (state: SignatureState | null) => ({ status: "ok", data: state });

/** The row of tabs under the route of the document screen, or of another one. */
async function renderRow(path = "/workspace/contract"): Promise<void> {
  const root = createRootRoute({ component: () => <DocumentTabs /> });
  const routes = ["/workspace/contract", "/settings"].map((route) =>
    createRoute({ getParentRoute: () => root, path: route, component: () => null }),
  );
  const router = createRouter({
    routeTree: root.addChildren(routes),
    history: createMemoryHistory({ initialEntries: [path] }),
  });
  render(<RouterProvider router={router} />);
  await screen.findByRole("status");
}

const line = () => screen.getByRole("status").textContent;
/** The button with the short text. Null when the app says nothing. */
const mark = () => screen.queryByRole("button", { name: /^(Signed|Signature)/ });
const open = (path: string) =>
  useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false });

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  signatureState.mockReset();
  useDocuments.setState({ documents: new Map(), activeDocId: null });
});

describe("the line about the signature", () => {
  it.each([
    [
      "unchanged",
      "Signed, no change",
      "This file is signed, and nothing was changed after the last signature.",
    ],
    [
      "added_after",
      "Signed, something was added",
      "This file is signed. Something was added after signing, and the signed part is unchanged.",
    ],
    [
      "changed",
      "Signed, changed",
      "This file was changed after signing, and its signature no longer matches it.",
    ],
    [
      "cannot_check",
      "Signature not checked",
      "This file has a digital signature that PDF Editor cannot check.",
    ],
  ] as const)("says that the opened file is %s, and that edits go to a copy", async (state, short, text) => {
    signatureState.mockResolvedValue(answer(state));
    open(CONTRACT);
    await renderRow();

    const sentence = `${text} Your edits go to a copy: Save asks for a new name.`;
    await waitFor(() => expect(line()).toBe(sentence));
    expect(signatureState).toHaveBeenCalledWith(CONTRACT);
    expect(mark()).toHaveTextContent(short);
    expect(mark()).toHaveAccessibleName(`${short}. ${sentence}`);

    // A person who sees the short text reads the full sentence with a click.
    await userEvent.click(mark() as HTMLElement);
    const panel = screen.getByRole("dialog", { name: short });
    expect(within(panel).getByText(sentence)).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(mark()).toHaveFocus());
  });

  // The boxes themselves are measured in the browser: jsdom has no layout.
  it("signature_line_moves_nothing", async () => {
    let answerLate = (_: unknown) => {};
    signatureState.mockImplementation(() => new Promise((resolve) => (answerLate = resolve)));
    open(OTHER);
    open(CONTRACT);
    await renderRow();
    const status = screen.getByRole("status");
    const tabs = screen.getByRole("navigation", { name: "Open documents" });
    const row = tabs.parentElement as HTMLElement;
    const before = tabs.outerHTML;
    const classes = row.className;

    await act(async () => answerLate(answer("unchanged")));

    expect(status).toHaveTextContent("is signed");
    expect(screen.getByRole("status")).toBe(status);
    expect(tabs.outerHTML).toBe(before);
    expect(row.className).toBe(classes);
    // The mark comes after the tabs, which give way and scroll.
    expect(tabs.compareDocumentPosition(mark() as Node)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(tabs).toHaveClass("flex-1", "min-w-0", "overflow-x-auto");
    expect(row).toHaveClass("h-9", "shrink-0");
  });

  it("goes with the file: another tab closes the sentence of the first one", async () => {
    signatureState.mockImplementation(async (path) =>
      answer(path === CONTRACT ? "unchanged" : null),
    );
    open(CONTRACT);
    await renderRow();
    await waitFor(() => expect(mark()).not.toBeNull());
    await userEvent.click(mark() as HTMLElement);
    act(() => open(OTHER));
    await waitFor(() => expect(mark()).toBeNull());
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("says after a save that the edits go into the copy", async () => {
    signatureState.mockImplementation(async (path) =>
      answer(path === CONTRACT ? "unchanged" : "changed"),
    );
    open(CONTRACT);
    await renderRow();
    await waitFor(() => expect(line()).toContain("go to a copy"));

    act(() => useDocuments.getState().setSavedPath(CONTRACT, COPY, null));

    await waitFor(() =>
      expect(line()).toBe(
        "This file was changed after signing, and its signature no longer matches it. " +
          "Your edits go into this copy.",
      ),
    );
  });

  // Undo of a tool puts the signed content back into the copy.
  it("says that the edits go to a new copy when the copy is right again", async () => {
    signatureState.mockResolvedValue(answer("unchanged"));
    open(CONTRACT);
    useDocuments.getState().setSavedPath(CONTRACT, COPY, null);
    await renderRow();

    await waitFor(() => expect(line()).toContain("go to a copy"));
  });

  it("does not show the late answer about another file", async () => {
    let answerLate = (_: unknown) => {};
    signatureState.mockImplementation((path) =>
      path === CONTRACT
        ? new Promise((resolve) => (answerLate = resolve))
        : Promise.resolve(answer("changed")),
    );
    open(CONTRACT);
    await renderRow();
    act(() => open(OTHER));
    await waitFor(() => expect(line()).toContain("changed after signing"));

    await act(async () => answerLate(answer("unchanged")));

    expect(line()).toContain("changed after signing");
  });

  it("shows no answer about the file before while the check of the next one runs", async () => {
    signatureState.mockImplementation((path) =>
      path === CONTRACT ? Promise.resolve(answer("unchanged")) : new Promise(() => {}),
    );
    open(CONTRACT);
    await renderRow();
    await waitFor(() => expect(line()).toContain("is signed"));

    act(() => open(OTHER));

    expect(line()).toBe("");
    expect(mark()).toBeNull();
  });

  it.each([
    ["the file has no signature", () => Promise.resolve(answer(null))],
    ["the file cannot be read", () => Promise.resolve({ status: "error", error: {} })],
    ["the check does not answer", () => Promise.reject(new Error("gone"))],
  ])("says nothing when %s", async (_name, check) => {
    signatureState.mockImplementation(check);
    open(CONTRACT);
    await renderRow();
    await waitFor(() => expect(signatureState).toHaveBeenCalled());

    expect(line()).toBe("");
    expect(mark()).toBeNull();
  });

  it("does not show on another screen", async () => {
    signatureState.mockResolvedValue(answer("unchanged"));
    open(CONTRACT);
    await renderRow("/settings");

    expect(line()).toBe("");
    expect(signatureState).not.toHaveBeenCalled();
  });
});
