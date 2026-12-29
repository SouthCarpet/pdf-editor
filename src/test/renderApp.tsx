// The frame of the app (`Layout`) around a few pages, under a router in memory.
// The caller mocks `@/bindings` and `@/tauri/bridge`.
import { act, render } from "@testing-library/react";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from "@tanstack/react-router";
import type { JSX } from "react";
import { vi } from "vitest";
import { Layout } from "@/components/Layout";

export interface RenderedApp {
  goTo: (path: string) => Promise<void>;
  place: () => string;
  unmount: () => void;
}

/** Shows the page at `first`. `pages` has the component of each address. */
export async function renderApp(
  pages: Record<string, () => JSX.Element>,
  first: string,
): Promise<RenderedApp> {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  const root = createRootRoute({
    component: () => (
      <Layout>
        <Outlet />
      </Layout>
    ),
  });
  const routes = Object.entries(pages).map(([path, component]) =>
    createRoute({ getParentRoute: () => root, path, component }),
  );
  const history = createMemoryHistory({ initialEntries: [first] });
  const router = createRouter({ routeTree: root.addChildren(routes), history });
  let view: ReturnType<typeof render> | undefined;
  await act(async () => {
    view = render(<RouterProvider router={router as never} />);
  });
  return {
    goTo: (path) => act(async () => history.push(path)),
    place: () => router.state.location.pathname,
    unmount: () => view?.unmount(),
  };
}
