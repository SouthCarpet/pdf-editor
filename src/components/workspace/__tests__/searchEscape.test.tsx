// One Escape closes one thing while the search is open (plan 177 A4, N6). The
// layers are the real Radix parts of the app and the keys are real events, so
// the test sees the order of the listeners that a user gets.
import { useState } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import * as Menu from "@radix-ui/react-dropdown-menu";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { stubResizeObserver } from "@/test/resizeObserver";
import { useWorkspaceShortcuts } from "../useWorkspaceShortcuts";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

/** A workspace with an open search box and one kind of layer. The names are
 * props, because the texts of this harness are no texts of the app. */
function Screen({ layer }: { layer: "dialog" | "popover" | "menu" }) {
  const [search, setSearch] = useState(true);
  const [dialog, setDialog] = useState(false);
  useWorkspaceShortcuts("a.pdf", { searchOpen: search, onCloseSearch: () => setSearch(false) });
  return (
    <>
      {search && <input aria-label="search" defaultValue="invoice" data-workspace-search-input />}
      {layer === "dialog" && (
        <>
          <button onClick={() => setDialog(true)}>{"open"}</button>
          <Dialog open={dialog} onOpenChange={setDialog}>
            <DialogContent closeLabel="close" aria-describedby={undefined}>
              <DialogTitle>{"layer"}</DialogTitle>
            </DialogContent>
          </Dialog>
        </>
      )}
      {layer === "popover" && (
        <Popover>
          <PopoverTrigger>{"open"}</PopoverTrigger>
          <PopoverContent>{"layer"}</PopoverContent>
        </Popover>
      )}
      {layer === "menu" && (
        <Menu.Root>
          <Menu.Trigger>{"open"}</Menu.Trigger>
          <Menu.Portal>
            <Menu.Content>
              <Menu.Item>{"layer"}</Menu.Item>
            </Menu.Content>
          </Menu.Portal>
        </Menu.Root>
      )}
    </>
  );
}

beforeEach(() => stubResizeObserver());
afterEach(() => vi.unstubAllGlobals());

it.each(["dialog", "popover", "menu"] as const)(
  "n6_escape_in_a_%s_closes_it_and_the_search_keeps_its_text",
  async (layer) => {
    render(<Screen layer={layer} />);
    await userEvent.click(screen.getByRole("button", { name: "open" }));
    expect(await screen.findByText("layer")).toBeInTheDocument();

    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByText("layer")).toBeNull());
    expect(screen.getByLabelText("search")).toHaveValue("invoice");

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByLabelText("search")).toBeNull();
  },
);
