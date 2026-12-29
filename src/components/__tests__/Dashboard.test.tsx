import { describe, it, expect, beforeEach, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import {
  createMemoryHistory,
  createRouter,
  createRootRoute,
  createRoute,
  RouterProvider,
} from "@tanstack/react-router";
import i18n from "@/i18n";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { useRecentFiles } from "@/stores/recentFilesStore";
import { Dashboard } from "../Dashboard";

function renderHome() {
  const rootRoute = createRootRoute({ component: () => <Dashboard /> });
  const indexRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: "/",
    component: () => null,
  });
  const router = createRouter({
    routeTree: rootRoute.addChildren([indexRoute]),
    history: createMemoryHistory({ initialEntries: ["/"] }),
  });
  return render(<RouterProvider router={router} />);
}

describe("Dashboard (Kaliber home)", () => {
  beforeEach(async () => {
    resetFakeBridge();
    useRecentFiles.setState({ files: [], loading: false });
    fakeBridge.invokeCommand.mockResolvedValue([]);
    await i18n.changeLanguage("en-GB");
  });

  // Oracle: plan 177 A6, controller call 10 (spec 6.6).
  it.each([
    ["Work in a document", ["Edit", "Organise", "Crop", "Compare"]],
    [
      "Work with files",
      [
        "Merge",
        "Split",
        "Extract Pages",
        "Compress",
        "Optimise",
        "Convert (Export)",
        "Convert (Import)",
        "Unlock",
      ],
    ],
  ])("has the group %s with its tools in this order", async (group, tools) => {
    renderHome();
    const region = await screen.findByRole("region", { name: group });
    expect(within(region).getByRole("heading", { level: 2, name: group })).toBeInTheDocument();
    expect(within(region).getAllByRole("link").map((link) => link.textContent)).toEqual(tools);
  });

  it("has no Projects section and no second name of the app", async () => {
    renderHome();
    expect(await screen.findByRole("heading", { level: 1, name: "Home" })).toBeInTheDocument();
    expect(screen.getAllByRole("heading", { level: 2 }).map((heading) => heading.textContent)).toEqual([
      "Work in a document",
      "Work with files",
      "Recent files",
    ]);
    expect(screen.queryByRole("link", { name: "Projects" })).toBeNull();
    expect(screen.queryByRole("link", { name: "Pipeline" })).toBeNull();
    expect(screen.queryByText("PDF Editor")).toBeNull();
  });

  it("has Open PDF as its one main action", async () => {
    renderHome();
    const open = await screen.findByRole("button", { name: "Open PDF" });
    expect(open).toHaveClass("k-btn-primary");
  });

  it("opens a recent file from a row button", async () => {
    useRecentFiles.setState({
      files: [{ path: "C:/docs/a.pdf", display_name: "a.pdf", last_opened_at: "2026-10-24" }],
    });
    fakeBridge.invokeCommand.mockResolvedValue([
      { path: "C:/docs/a.pdf", display_name: "a.pdf", last_opened_at: "2026-10-24" },
    ]);
    renderHome();
    const row = await screen.findByRole("button", { name: "a.pdf" });
    expect(row.className).toContain("k-list-item");
  });
});
