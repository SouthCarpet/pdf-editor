// Plan 177 A6, part H1. A hidden text for a screen reader is placed absolutely.
// When the region that scrolls is not its containing block, the text under a
// list of 60 files makes the whole window scroll to an empty page. jsdom has no
// layout, so this test holds the rule and not the height.
import { render, screen } from "@testing-library/react";
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import { expect, it, vi } from "vitest";
import "@/i18n";

vi.mock("@/bindings", () => ({
  commands: new Proxy({}, { get: () => async () => ({ status: "ok", data: [] }) }),
}));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

import { Layout } from "@/components/Layout";

it("keeps the hidden texts of a long page inside the region that scrolls", async () => {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  const routeTree = createRootRoute({ component: () => <Layout>page</Layout> });
  const history = createMemoryHistory({ initialEntries: ["/"] });
  render(<RouterProvider router={createRouter({ routeTree, history })} />);
  expect(await screen.findByRole("main")).toHaveClass("relative", "overflow-auto");
});
