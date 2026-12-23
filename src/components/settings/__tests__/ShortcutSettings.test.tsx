// Plan 177 A3 P3: the shortcut list of Settings, as the user sees it. Oracle:
// sub-plan A3 "P3" (M6, M7), spec 6.4 and the brief: name, key, Change, Reset
// for a changed row, Reset all with a question, fixed rows say so.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { ShortcutList } from "@/components/shell/ShortcutList";
import { useWorkspaceShortcuts } from "@/components/workspace/useWorkspaceShortcuts";
import { useAppStore } from "@/stores/appStore";
import { historyStore } from "@/stores/historyStore";
import { ShortcutSettings } from "../ShortcutSettings";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({ commands: {} }));

const undo = vi.fn();

/** Settings beside a mounted workspace, so that a command can run. */
function Harness() {
  useWorkspaceShortcuts("C:\\docs\\a.pdf");
  return <ShortcutSettings />;
}

const row = (name: string) => within(screen.getByRole("listitem", { name }));
const change = (name: string) => row(name).getByRole("button", { name: `Change the key of ${name}` });
const keyOf = (name: string) => row(name).getByTestId("shortcut-keys").textContent;

async function record(name: string, keys: string) {
  const user = userEvent.setup();
  await user.click(change(name));
  await user.keyboard(keys);
  return user;
}

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  localStorage.clear();
  useAppStore.setState({ shortcuts: {} });
  undo.mockReset();
  historyStore.setState({ undo });
});

describe("the list", () => {
  it("shows name, key and Change for a changeable command, and says which rows are fixed", () => {
    render(<Harness />);
    expect(keyOf("Undo")).toBe("Ctrl+Z");
    expect(change("Undo")).toBeEnabled();
    expect(row("Print").getByText("Fixed")).toBeInTheDocument();
    expect(row("Print").queryByRole("button")).toBeNull();
    expect(keyOf("Merge")).toBe("No key");
    expect(screen.queryByRole("button", { name: /^Reset the key/ })).toBeNull();
  });

  it("changes a key, shows Reset for that row only, and the help list shows the new key", async () => {
    const view = render(<Harness />);
    await record("Undo", "{Control>}j{/Control}");
    expect(keyOf("Undo")).toBe("Ctrl+J");
    expect(screen.getAllByRole("button", { name: /^Reset the key/ })).toHaveLength(1);
    view.unmount();

    render(<ShortcutList />);
    expect(screen.getByText("Undo").closest("div")).toHaveTextContent("Ctrl + J");
  });

  it("new key runs the command and the old key does not", async () => {
    render(<Harness />);
    await record("Undo", "{Control>}j{/Control}");
    expect(undo).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: "z", ctrlKey: true });
    expect(undo).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: "j", ctrlKey: true });
    expect(undo).toHaveBeenCalledTimes(1);
  });

  it("resets one row", async () => {
    render(<Harness />);
    const user = await record("Undo", "{Control>}j{/Control}");
    await user.click(row("Undo").getByRole("button", { name: "Reset the key of Undo" }));
    expect(keyOf("Undo")).toBe("Ctrl+Z");
    expect(useAppStore.getState().shortcuts).toEqual({});
  });

  it("asks before Reset all, and Cancel keeps the keys", async () => {
    render(<Harness />);
    const user = await record("Undo", "{Control>}j{/Control}");
    await record("Merge", "{Control>}m{/Control}");

    await user.click(screen.getByRole("button", { name: "Reset all" }));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }));
    expect(keyOf("Undo")).toBe("Ctrl+J");

    await user.click(screen.getByRole("button", { name: "Reset all" }));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Reset all" }));
    expect(keyOf("Undo")).toBe("Ctrl+Z");
    expect(keyOf("Merge")).toBe("No key");
  });
});

describe("recording", () => {
  it("runs no command while the user records a key", async () => {
    render(<Harness />);
    const user = userEvent.setup();
    await user.click(change("Merge"));
    expect(screen.getByRole("status")).toHaveTextContent("Press the new key. Esc cancels.");
    fireEvent.keyDown(window, { key: "z", ctrlKey: true });
    expect(undo).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    fireEvent.keyDown(window, { key: "z", ctrlKey: true });
    expect(undo).toHaveBeenCalledTimes(1);
  });

  it("Esc cancels and stores nothing", async () => {
    render(<Harness />);
    await record("Undo", "{Escape}");
    expect(keyOf("Undo")).toBe("Ctrl+Z");
    expect(useAppStore.getState().shortcuts).toEqual({});
    expect(screen.queryByText("Press the new key. Esc cancels.")).toBeNull();
  });

  it("Tab leaves the field, ends the recording and stores nothing", async () => {
    render(<Harness />);
    const user = userEvent.setup();
    await user.click(change("Undo"));
    await user.tab();
    expect(change("Undo")).not.toHaveFocus();
    expect(screen.queryByText("Press the new key. Esc cancels.")).toBeNull();
    fireEvent.keyDown(window, { key: "z", ctrlKey: true });
    expect(undo).toHaveBeenCalledTimes(1);
  });

  it("waits past a modifier, a dead key and an input method", async () => {
    render(<Harness />);
    await record("Undo", "{Control}{Shift}{Alt}");
    const button = change("Undo");
    fireEvent.keyDown(button, { key: "Dead", code: "Equal" });
    fireEvent.keyDown(button, { key: "a", ctrlKey: true, isComposing: true });
    expect(screen.getByRole("status")).toHaveTextContent("Press the new key. Esc cancels.");
    expect(useAppStore.getState().shortcuts).toEqual({});
  });

  it("ends the recording when Settings closes", async () => {
    const view = render(<ShortcutSettings />);
    await userEvent.setup().click(change("Undo"));
    view.unmount();
    render(<Harness />);
    fireEvent.keyDown(window, { key: "z", ctrlKey: true });
    expect(undo).toHaveBeenCalledTimes(1);
  });

  it("shows the conflict with the name of the other command, and changes nothing", async () => {
    render(<Harness />);
    await record("Undo", "{Control>}p{/Control}");
    expect(row("Undo").getByRole("alert")).toHaveTextContent(
      "Ctrl+P is the key of Print. Choose another key.",
    );
    expect(keyOf("Undo")).toBe("Ctrl+Z");
    expect(keyOf("Print")).toBe("Ctrl+P");
    expect(useAppStore.getState().shortcuts).toEqual({});
  });

  it("says why it refuses a reserved key and a single letter for Save", async () => {
    render(<Harness />);
    await record("Undo", "{Enter}");
    expect(row("Undo").getByRole("alert")).toHaveTextContent(
      "This key has a fixed use in PDF Editor or in Windows. Choose another key.",
    );
    await record("Save", "k");
    expect(row("Save").getByRole("alert")).toHaveTextContent(
      "This command also works in a text field. Use Ctrl with the key, or a function key.",
    );
    expect(useAppStore.getState().shortcuts).toEqual({});
  });

  it("names the command that holds the default key when Reset is blocked", async () => {
    render(<Harness />);
    const user = await record("Undo", "{Control>}j{/Control}");
    await record("Merge", "{Control>}z{/Control}");
    await user.click(row("Undo").getByRole("button", { name: "Reset the key of Undo" }));
    expect(row("Undo").getByRole("alert")).toHaveTextContent(
      "Ctrl+Z is the key of Merge. Choose another key.",
    );
    expect(keyOf("Undo")).toBe("Ctrl+J");
  });
});
