// Phase 17 Task 84 + Phase 18 Task 90h - WCAG 2.1 AA pass.
//
// Renders each route's primary component in jsdom under a minimal
// provider stack (TanStack Router memory history + QueryClient + i18n)
// and asserts axe-core finds zero violations of the configured rules.
//
// Fakes app-owned Tauri boundaries so mounted stores do not reject before
// axe can inspect the real DOM.
import { describe, it, expect, vi, beforeAll } from "vitest";
import { render, waitFor } from "@testing-library/react";
import { axe } from "vitest-axe";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  createMemoryHistory,
  createRouter,
  createRootRoute,
  createRoute,
  RouterProvider,
} from "@tanstack/react-router";

import "@/i18n";
import { useJobsStore } from "@/stores/jobsStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

vi.mock("@/bindings", () => {
  const stub = vi.fn(async () => ({ status: "ok", data: null }));
  const handler: ProxyHandler<Record<string, unknown>> = {
    get: () => stub,
  };
  return {
    commands: new Proxy({}, handler),
    events: new Proxy({}, handler),
  };
});

beforeAll(() => {
  // Some Radix primitives query matchMedia for prefers-reduced-motion etc.
  if (typeof window.matchMedia !== "function") {
    Object.defineProperty(window, "matchMedia", {
      value: (q: string) => ({
        matches: false,
        media: q,
        onchange: null,
        addListener: () => {},
        removeListener: () => {},
        addEventListener: () => {},
        removeEventListener: () => {},
        dispatchEvent: () => false,
      }),
    });
  }
});

function renderWithProviders(node: React.ReactNode, address: string) {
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
    history: createMemoryHistory({ initialEntries: [address] }),
  });
  return render(
    <QueryClientProvider client={qc}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

// Helper to keep each `it` body small + consistent. Each route's primary
// component is imported lazily so the failure surface (when a route
// regresses) is localized to its own test.
async function expectNoViolations(loader: () => Promise<React.ReactElement>, address = "/") {
  const node = await loader();
  const { container } = renderWithProviders(node, address);
  await waitFor(() => expect(container.childElementCount).toBeGreaterThan(0));
  const results = await axe(container);
  expect(results.violations).toEqual([]);
}

describe("a11y", () => {
  // --- existing layout shells --------------------------------------------
  it("Dashboard has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { Dashboard } = await import("@/components/Dashboard");
      return <Dashboard />;
    });
  });

  it("TopBar has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { TopBar } = await import("@/components/TopBar");
      return <TopBar onOpenHelp={() => {}} />;
    });
  });

  it("FileDropzone has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { FileDropzone } = await import("@/components/FileDropzone");
      return <FileDropzone onFiles={() => {}} />;
    });
  });

  it("ProgressList has no axe violations", async () => {
    await expectNoViolations(async () => {
      useJobsStore.setState({ jobs: new Map() });
      useJobsStore.getState().start("a11y-job", "merge", ["document.pdf"]);
      useJobsStore.getState().hear({ type: "progress", job_id: "a11y-job", ratio: 0.5 });
      const { ProgressList } = await import("@/components/ProgressList");
      return <ProgressList tools={["merge"]} />;
    });
  });

  it("GeneralSettings has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { GeneralSettings } = await import(
        "@/components/settings/GeneralSettings"
      );
      return <GeneralSettings />;
    });
  });

  // --- Phase 18 Task 90h: per-route coverage -----------------------------
  it("MergeTool route has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { MergeTool } = await import("@/components/tools/MergeTool");
      return <MergeTool />;
    });
  });

  it("SplitTool route has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { SplitTool } = await import("@/components/tools/SplitTool");
      return <SplitTool />;
    });
  });

  it("ExtractTool route has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { ExtractTool } = await import("@/components/tools/ExtractTool");
      return <ExtractTool />;
    });
  });

  it("CompressTool route has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { CompressTool } = await import("@/components/tools/CompressTool");
      return <CompressTool />;
    });
  });

  it("OptimizeTool route has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { OptimizeTool } = await import("@/components/tools/OptimizeTool");
      return <OptimizeTool />;
    });
  });

  it("UnlockTool route has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { UnlockTool } = await import("@/components/tools/UnlockTool");
      return <UnlockTool />;
    });
  });

  it.each(["/?direction=export", "/?direction=import"])(
    "ConvertTool has no axe violations at %s",
    async (address) => {
      await expectNoViolations(async () => {
        const { ConvertTool } = await import("@/components/tools/ConvertTool");
        return <ConvertTool />;
      }, address);
    },
  );

  it("a list of files that can move has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { FileList } = await import("@/components/files/FileList");
      const files = ["a", "b", "c"].map((id) => ({ id, path: `C:\\in\\${id}.pdf`, version: id }));
      return <FileList files={files} onRemove={() => {}} onMove={() => {}} onEmpty={() => {}} />;
    });
  });

  it("ProjectList route has no axe violations", async () => {
    await expectNoViolations(async () => {
      const { ProjectList } = await import("@/components/projects/ProjectList");
      return <ProjectList />;
    });
  });
});
