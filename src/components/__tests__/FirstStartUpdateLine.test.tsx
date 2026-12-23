// Plan 177 A2, task 3 (spec 6.3, controller calls 6 and 7): the first-start
// line of the update check, driven through `Layout` and the Settings page. The
// generated route tree is not used: it loads pdf.js, which jsdom cannot run.
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from "@tanstack/react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const updateCommands = vi.hoisted(() => ({
  buildInfo: vi.fn(),
  checkForUpdate: vi.fn(),
  getUpdatePrefs: vi.fn(),
  listOcrBackends: async () => [],
  listOcrLanguages: async () => ({
    status: "ok",
    data: { languages: [], download_error: null },
  }),
  libreofficeInstalled: async () => ({ status: "ok", data: true }),
  setUpdateCheckEnabled: vi.fn(),
}));

vi.mock("@/bindings", () => {
  // Every other command of the shell answers "nothing there".
  const empty = async () => ({ status: "ok", data: [] });
  return {
    commands: new Proxy(updateCommands as Record<string, unknown>, {
      get: (target, name: string) => target[name] ?? empty,
    }),
  };
});
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

import { Layout } from "@/components/Layout";
import { SettingsPage } from "@/components/settings/SettingsPage";
import { ONBOARDED_KEY } from "@/components/shell/tour";
import i18n from "@/i18n";
import { useUpdateStore } from "@/stores/updateStore";

const LABEL = "Check for new versions on GitHub";

function storedPrefs(enabled: boolean, answered: boolean) {
  updateCommands.getUpdatePrefs.mockResolvedValue({
    status: "ok",
    data: { enabled, answered, skipped_version: null, notice_hidden: false },
  });
}

/** Starts the app at the Tools page and waits until the choices are read. */
async function startApp() {
  const root = createRootRoute({
    component: () => (
      <Layout>
        <Outlet />
      </Layout>
    ),
  });
  const page = (path: string, component: () => React.ReactNode) =>
    createRoute({ getParentRoute: () => root, path, component });
  const router = createRouter({
    routeTree: root.addChildren([page("/", () => null), page("/settings", SettingsPage)]),
    history: createMemoryHistory({ initialEntries: ["/"] }),
  });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  );
  await screen.findByRole("navigation", { name: "Sections of PDF Editor" });
  await waitFor(() => expect(useUpdateStore.getState().enabled).not.toBeNull());
}

async function openSettings() {
  await userEvent.click(screen.getByRole("link", { name: "Settings" }));
  await screen.findByRole("region", { name: "About PDF Editor" });
}

const line = () => screen.queryByRole("checkbox", { name: LABEL });
const ok = () => screen.getByRole("button", { name: "OK" });

beforeEach(async () => {
  localStorage.clear();
  localStorage.setItem(ONBOARDED_KEY, "1");
  await i18n.changeLanguage("en-GB");
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  vi.stubGlobal("scrollTo", () => {});
  useUpdateStore.setState(useUpdateStore.getInitialState(), true);
  updateCommands.buildInfo
    .mockReset()
    .mockResolvedValue({ version: "1.2.0", commit: "unknown", dirty: false });
  updateCommands.checkForUpdate.mockReset().mockResolvedValue({
    status: "connection_error",
    current_version: "1.2.0",
    latest_version: null,
    tag: null,
    release_url: null,
    detail: "dns error",
  });
  updateCommands.getUpdatePrefs.mockReset();
  updateCommands.setUpdateCheckEnabled.mockReset().mockResolvedValue({ status: "ok", data: null });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("FirstStartUpdateLine", () => {
  it("first_start_line_shows_ticked_until_answered", async () => {
    storedPrefs(true, false);
    await startApp();
    expect(await screen.findByRole("checkbox", { name: LABEL })).toBeChecked();

    await userEvent.click(ok());

    await waitFor(() => expect(line()).toBeNull());
    expect(updateCommands.setUpdateCheckEnabled.mock.calls).toEqual([[true]]);
  });

  // The line leaves the page with the OK button; the focus must not fall to
  // <body>, or a keyboard user starts again from the top of the window.
  it("ok_moves_focus_to_main_region", async () => {
    storedPrefs(true, false);
    await startApp();
    await screen.findByRole("checkbox", { name: LABEL });

    ok().focus();
    await userEvent.keyboard("{Enter}");

    await waitFor(() => expect(line()).toBeNull());
    expect(screen.getByRole("main")).toHaveFocus();
  });

  it.each([true, false])("shows no line when the stored answer is %s", async (enabled) => {
    storedPrefs(enabled, true);

    await startApp();

    expect(line()).toBeNull();
    // Mechanism M3, false alarm: a stored "on" checks at the start itself.
    expect(updateCommands.checkForUpdate).toHaveBeenCalledTimes(enabled ? 1 : 0);
  });

  it("shows no line when the stored choices cannot be read", async () => {
    updateCommands.getUpdatePrefs.mockRejectedValue(new Error("ipc down"));

    await startApp();

    expect(line()).toBeNull();
    expect(updateCommands.checkForUpdate).not.toHaveBeenCalled();
  });

  it("no_request_before_first_line_is_answered", async () => {
    storedPrefs(true, false);
    await startApp();
    await openSettings();
    expect(line()).toBeInTheDocument();
    expect(updateCommands.checkForUpdate).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole("checkbox", { name: LABEL }));
    await userEvent.click(ok());

    await waitFor(() => expect(line()).toBeNull());
    expect(updateCommands.setUpdateCheckEnabled.mock.calls).toEqual([[false]]);
    expect(screen.getByTestId("update-status")).toHaveTextContent("Update checks are off");
    expect(updateCommands.checkForUpdate).not.toHaveBeenCalled();
  });

  it("ok_with_tick_runs_one_start_check", async () => {
    storedPrefs(true, false);
    await startApp();

    await userEvent.click(ok());

    await waitFor(() => expect(updateCommands.checkForUpdate).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(useUpdateStore.getState().checking).toBe(false));
    // The connection error of a start check shows nowhere.
    expect(screen.queryByText(/dns error/)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    // A new mount of the shell (React StrictMode) starts no second check.
    await act(() => useUpdateStore.getState().check("start"));
    expect(updateCommands.checkForUpdate).toHaveBeenCalledTimes(1);
  });

  it("failed_save_keeps_the_line", async () => {
    storedPrefs(true, false);
    updateCommands.setUpdateCheckEnabled.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "file_locked" } },
    });
    await startApp();

    await userEvent.click(ok());

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The answer was not saved: The file is open in another program. Close it there, then try again."
    );
    expect(line()).toBeChecked();
    expect(ok()).toBeEnabled();
    expect(updateCommands.checkForUpdate).not.toHaveBeenCalled();
  });

  it("an answer in Settings closes the line", async () => {
    storedPrefs(true, false);
    await startApp();
    await openSettings();

    await userEvent.click(screen.getByRole("switch", { name: "Check GitHub for new versions" }));

    await waitFor(() => expect(line()).toBeNull());
    expect(updateCommands.setUpdateCheckEnabled.mock.calls).toEqual([[false]]);
    expect(updateCommands.checkForUpdate).not.toHaveBeenCalled();
  });
});
