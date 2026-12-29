import { readdirSync } from "node:fs";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { checkForUpdate, getUpdatePrefs, setSkippedVersion, setUpdateNoticeHidden } = vi.hoisted(
  () => ({
    checkForUpdate: vi.fn(),
    getUpdatePrefs: vi.fn(),
    setSkippedVersion: vi.fn(),
    setUpdateNoticeHidden: vi.fn(),
  }),
);

vi.mock("@/bindings", () => ({
  commands: { checkForUpdate, getUpdatePrefs, setSkippedVersion, setUpdateNoticeHidden },
}));

import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import { ThemeProvider } from "../ThemeProvider";
import { TopBar } from "../TopBar";
import { useAppStore } from "@/stores/appStore";
import { useUpdateStore } from "@/stores/updateStore";
import { LANGUAGES } from "@/lib/languages";
import { Toaster } from "@/components/ui/toaster";
import i18n from "@/i18n";

const PATHS = ["/", "/projects", "/pipeline", "/settings", "/tools/merge", "/workspace/doc"];

const openHelp = vi.fn();

async function renderAt(path: string) {
  const rootRoute = createRootRoute({
    component: () => (
      <ThemeProvider>
        <TopBar onOpenHelp={openHelp} />
        <Toaster />
      </ThemeProvider>
    ),
  });
  const routes = PATHS.map((p) =>
    createRoute({ getParentRoute: () => rootRoute, path: p, component: () => null }),
  );
  const router = createRouter({
    routeTree: rootRoute.addChildren(routes),
    history: createMemoryHistory({ initialEntries: [path] }),
  });
  render(<RouterProvider router={router} />);
  return within(await screen.findByRole("navigation", { name: "Sections of PDF Editor" }));
}

beforeEach(async () => {
  localStorage.clear();
  await i18n.changeLanguage("en-GB");
  useAppStore.setState({ language: null });
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  useUpdateStore.setState(useUpdateStore.getInitialState(), true);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("TopBar", () => {
  it("shows the four sections in order, Settings last", async () => {
    const nav = await renderAt("/");
    expect(nav.getAllByRole("link").map((link) => link.textContent)).toEqual([
      "Home",
      "Projects",
      "Pipeline",
      "Settings",
    ]);
  });

  it.each([
    ["/", "Home"],
    ["/tools/merge", "Home"],
    ["/projects", "Projects"],
    ["/pipeline", "Pipeline"],
    ["/settings", "Settings"],
  ])("marks the section of %s as current", async (path, label) => {
    const nav = await renderAt(path);
    const current = nav.getAllByRole("link").filter((l) => l.getAttribute("aria-current") === "page");
    expect(current.map((link) => link.textContent)).toEqual([label]);
  });

  it("marks no section on a document page", async () => {
    const nav = await renderAt("/workspace/doc");
    const current = nav.getAllByRole("link").filter((l) => l.getAttribute("aria-current") === "page");
    expect(current).toEqual([]);
  });

  it("carries the onboarding hook on the Settings tab only", async () => {
    const nav = await renderAt("/");
    const hooked = nav
      .getAllByRole("link")
      .filter((link) => link.getAttribute("data-onboard") === "settings");
    expect(hooked.map((link) => link.textContent)).toEqual(["Settings"]);
  });

  it("shows the quiet update line only when an update was found", async () => {
    await renderAt("/");
    expect(screen.queryByText("Update available")).toBeNull();

    useUpdateStore.setState({ updateFlag: true });
    const line = await screen.findByText("Update available");
    expect(line.closest("a")).toHaveAttribute("href", "/settings");
    expect(screen.queryByTestId("update-dot")).toBeNull();
  });
});

// Plan 177 A2, task 2 (spec 6.3): the close question of the update notice.
describe("TopBar update notice", () => {
  /** What the backend has stored; the setters change it, as Rust does. */
  let stored = { skipped_version: null as string | null, notice_hidden: false };

  beforeEach(() => {
    stored = { skipped_version: null, notice_hidden: false };
    getUpdatePrefs.mockReset().mockImplementation(async () => ({
      status: "ok",
      data: { enabled: true, answered: true, ...stored },
    }));
    setSkippedVersion.mockReset().mockImplementation(async (version: string | null) => {
      stored.skipped_version = version;
      return { status: "ok", data: null };
    });
    setUpdateNoticeHidden.mockReset().mockImplementation(async (hidden: boolean) => {
      stored.notice_hidden = hidden;
      return { status: "ok", data: null };
    });
  });

  /** A new app run: a new store, then the start check that finds `version`. */
  async function startWithRelease(version: string) {
    checkForUpdate.mockReset().mockResolvedValue({
      status: "available",
      current_version: "1.2.0",
      latest_version: version,
      tag: `v${version}`,
      release_url: null,
      detail: null,
    });
    act(() => useUpdateStore.setState(useUpdateStore.getInitialState(), true));
    await act(() => useUpdateStore.getState().check("start"));
    expect(checkForUpdate).toHaveBeenCalledTimes(1);
  }

  const notice = () => screen.queryByText("Update available");

  async function openQuestion() {
    await userEvent.click(screen.getByRole("button", { name: "Close the update notice" }));
    return screen.findByRole("dialog", { name: "Close the update notice?" });
  }

  it("offers three choices and focuses Remind me later", async () => {
    await renderAt("/");
    await startWithRelease("1.2.1");

    const question = await openQuestion();

    expect(within(question).getAllByRole("button").map((button) => button.textContent)).toEqual([
      "Remind me later",
      "Skip this version",
      "Don't show again",
    ]);
    expect(screen.getByRole("button", { name: "Remind me later" })).toHaveFocus();
  });

  it("skip_version_hides_notice_until_newer", async () => {
    await renderAt("/");
    await startWithRelease("1.2.1");

    await openQuestion();
    await userEvent.click(screen.getByRole("button", { name: "Skip this version" }));

    await waitFor(() => expect(notice()).toBeNull());
    expect(setSkippedVersion).toHaveBeenCalledWith("1.2.1");
    await startWithRelease("1.2.1");
    expect(notice()).toBeNull();
    await startWithRelease("1.2.2");
    expect(notice()).toBeInTheDocument();
  });

  it.each([
    ["Escape", () => userEvent.keyboard("{Escape}")],
    ["the choice itself", () => userEvent.click(screen.getByRole("button", { name: "Remind me later" }))],
    ["a click outside", () => userEvent.click(screen.getByRole("navigation"))],
  ])("notice_close_default_is_remind_later: %s", async (_name, close) => {
    await renderAt("/");
    await startWithRelease("1.2.1");

    await openQuestion();
    await close();

    await waitFor(() => expect(notice()).toBeNull());
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(setSkippedVersion).not.toHaveBeenCalled();
    expect(setUpdateNoticeHidden).not.toHaveBeenCalled();
    await startWithRelease("1.2.1");
    expect(notice()).toBeInTheDocument();
  });

  it("dont_show_again_keeps_check_and_settings_line", async () => {
    await renderAt("/");
    await startWithRelease("1.2.1");

    await openQuestion();
    await userEvent.click(screen.getByRole("button", { name: "Don't show again" }));

    await waitFor(() => expect(notice()).toBeNull());
    expect(setUpdateNoticeHidden).toHaveBeenCalledWith(true);
    // The next start still asks GitHub (`startWithRelease` checks the call),
    // also for a newer version. The Settings half of this rule is in
    // BuildInfoSettings.test.tsx.
    await startWithRelease("1.2.2");
    expect(notice()).toBeNull();
  });

  it("moves the focus to the Settings tab after Escape, because the notice is gone", async () => {
    await renderAt("/");
    await startWithRelease("1.2.1");

    await openQuestion();
    await userEvent.keyboard("{Escape}");

    await waitFor(() => expect(screen.getByRole("link", { name: "Settings" })).toHaveFocus());
  });

  it("a choice that is not stored hides the notice for this run and says why", async () => {
    setSkippedVersion.mockResolvedValue({
      status: "error",
      error: { key: "io_error", data: { detail: "disk_full" } },
    });
    await renderAt("/");
    await startWithRelease("1.2.1");

    await openQuestion();
    await userEvent.click(screen.getByRole("button", { name: "Skip this version" }));

    await waitFor(() => expect(notice()).toBeNull());
    expect(await screen.findByText("The choice was not saved")).toBeInTheDocument();
    expect(
      screen.getByText("The disk is full. Make space on the disk, or save to a different disk."),
    ).toBeInTheDocument();
    await startWithRelease("1.2.1");
    expect(notice()).toBeInTheDocument();
  });
});

// Plan 177 A6, controller call 17: Help is in the top bar, and there is no footer.
describe("TopBar help", () => {
  it.each(PATHS)("has Help on %s, with its key", async (path) => {
    openHelp.mockReset();
    await renderAt(path);
    const help = screen.getByRole("button", { name: "Help" });
    expect(help).toHaveAttribute("title", "Help (F1)");
    expect(help).toHaveAttribute("aria-keyshortcuts", "F1");
    await userEvent.click(help);
    expect(openHelp).toHaveBeenCalledTimes(1);
  });
});

describe("TopBar language list", () => {
  const folders = readdirSync("src/locales");
  const names = LANGUAGES.filter((language) => folders.includes(language.code)).map(
    (language) => language.name
  );
  const control = () => screen.getByRole("button", { name: "Language" });
  const items = () => screen.findAllByRole("menuitemradio");

  it.each(["{Enter}", " "])("opens with %j, moves with arrows and closes with Escape", async (key) => {
    await renderAt("/");
    expect(control()).toHaveTextContent("EN-GB");
    control().focus();

    await userEvent.keyboard(key);
    const list = await items();

    expect(list.map((item) => item.textContent)).toEqual(names);
    expect(list.map((item) => item.getAttribute("aria-checked"))).toEqual(
      names.map((name) => String(name === "English (UK)"))
    );
    expect(list[0]).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(list[1]).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    expect(control()).toHaveFocus();
  });

  it("changes the language of the app and keeps the choice", async () => {
    await renderAt("/");

    await userEvent.click(control());
    await userEvent.click(await screen.findByRole("menuitemradio", { name: "Slovenčina" }));

    expect(await screen.findByRole("navigation", { name: "Sekcie PDF Editora" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Jazyk" })).toHaveTextContent("SK");
    expect(useAppStore.getState().language).toBe("sk");
    expect(localStorage.getItem("i18nextLng")).toBe("sk");
  });

  it("keeps the current language when the user picks it, as a choice", async () => {
    await renderAt("/");

    await userEvent.click(control());
    await userEvent.click(await screen.findByRole("menuitemradio", { name: "English (UK)" }));

    expect(useAppStore.getState().language).toBe("en-GB");
  });
});
