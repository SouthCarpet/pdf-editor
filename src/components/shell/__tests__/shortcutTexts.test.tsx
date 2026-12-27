// Plan 177 A3 P3, Step 4: each text that names a key reads the current key.
import { beforeEach, describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { useAppStore } from "@/stores/appStore";
import { AppFooter } from "../AppFooter";
import { HelpPanel } from "../HelpPanel";

const help = () => <HelpPanel open onOpenChange={() => {}} onShowTour={() => {}} />;

async function saveHelp() {
  await userEvent.setup().click(screen.getByText("Save and close"));
  return screen.getByText(/When a document has unsaved changes/);
}

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  useAppStore.setState({ shortcuts: {} });
});

describe("texts that name a key", () => {
  it("the save topic names the default key", async () => {
    render(help());
    expect(await saveHelp()).toHaveTextContent("Press Ctrl+S to save.");
  });

  it("the save topic names the key of the user", async () => {
    useAppStore.setState({ shortcuts: { save: { key: "j", ctrl: true, shift: false } } });
    render(help());
    expect(await saveHelp()).toHaveTextContent("Press Ctrl+J to save.");
  });

  it("the save topic names no key when Save has none", async () => {
    // As after an update: the user's key of Undo is the default key of Save.
    useAppStore.setState({ shortcuts: { undo: { key: "s", ctrl: true, shift: false } } });
    render(help());
    expect(await saveHelp()).toHaveTextContent("Use Save in the toolbar.");
  });

  it("the footer names F1 and Ctrl+comma in the language of the app", async () => {
    await i18n.changeLanguage("sk");
    // The footer reads the route: it says more in an open document.
    const route = createRootRoute({ component: () => <AppFooter onOpenHelp={() => {}} /> });
    render(<RouterProvider router={createRouter({ routeTree: route, history: createMemoryHistory() })} />);
    expect(await screen.findByText("F1 otvorí Pomocníka. Ctrl+čiarka otvorí Nastavenia.")).toBeInTheDocument();
  });
});
