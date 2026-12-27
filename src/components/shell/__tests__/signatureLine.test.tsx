// Plan 177 A5, controller call 29: the line about the signature of the
// document on screen. Oracle: the call and the brief of part R (four answers,
// it says where the edits go, it moves nothing when it comes late, no answer
// about another file).
import { act, render, screen, waitFor } from "@testing-library/react";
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

import { AppFooter } from "../AppFooter";

const CONTRACT = "A:\\docs\\contract.pdf";
const OTHER = "A:\\docs\\other.pdf";
const COPY = "A:\\docs\\copy.pdf";
const HINT = /opens Help/;

const answer = (state: SignatureState | null) => ({ status: "ok", data: state });

/** The footer under the route of the document screen, or of another one. */
async function renderFooter(path = "/workspace/contract"): Promise<void> {
  const root = createRootRoute({ component: () => <AppFooter onOpenHelp={() => {}} /> });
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
const open = (path: string) =>
  useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: false });

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  signatureState.mockReset();
  useDocuments.setState({ documents: new Map(), activeDocId: null });
});

describe("the line about the signature", () => {
  it.each([
    ["unchanged", "This file is signed, and nothing was changed after the last signature."],
    [
      "added_after",
      "This file is signed. Something was added after signing, and the signed part is unchanged.",
    ],
    ["changed", "This file was changed after signing, and its signature no longer matches it."],
    ["cannot_check", "This file has a digital signature that PDF Editor cannot check."],
  ] as const)("says that the opened file is %s, and that edits go to a copy", async (state, text) => {
    signatureState.mockResolvedValue(answer(state));
    open(CONTRACT);
    await renderFooter();

    await waitFor(() =>
      expect(line()).toBe(`${text} Your edits go to a copy: Save asks for a new name.`),
    );
    expect(signatureState).toHaveBeenCalledWith(CONTRACT);
    expect(screen.queryByText(HINT)).toBeNull();
  });

  it("says after a save that the edits go into the copy", async () => {
    signatureState.mockImplementation(async (path) =>
      answer(path === CONTRACT ? "unchanged" : "changed"),
    );
    open(CONTRACT);
    await renderFooter();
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
    await renderFooter();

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
    await renderFooter();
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
    await renderFooter();
    await waitFor(() => expect(line()).toContain("is signed"));

    act(() => open(OTHER));

    expect(line()).toBe("");
    expect(screen.getByText(HINT)).toBeInTheDocument();
  });

  it.each([
    ["the file has no signature", () => Promise.resolve(answer(null))],
    ["the file cannot be read", () => Promise.resolve({ status: "error", error: {} })],
    ["the check does not answer", () => Promise.reject(new Error("gone"))],
  ])("leaves the hint when %s", async (_name, check) => {
    signatureState.mockImplementation(check);
    open(CONTRACT);
    await renderFooter();
    await waitFor(() => expect(signatureState).toHaveBeenCalled());

    expect(line()).toBe("");
    expect(screen.getByText(HINT)).toBeInTheDocument();
  });

  it("does not show on another screen", async () => {
    signatureState.mockResolvedValue(answer("unchanged"));
    open(CONTRACT);
    await renderFooter("/settings");

    expect(line()).toBe("");
    expect(signatureState).not.toHaveBeenCalled();
  });
});
