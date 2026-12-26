// Oracle: spec 6.5 and plan 177 A5, controller calls 15, 16 and 17.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { stubResizeObserver } from "@/test/resizeObserver";
import type { SignatureRecord } from "@/bindings";

const PAID: SignatureRecord = {
  id: "paid",
  name: "Paid",
  kind: "stamp",
  file_path: "A:\\signatures\\paid.png",
  width: 2000,
  height: 700,
};
const MINE: SignatureRecord = { ...PAID, id: "mine", name: "My name", kind: "signature" };

const commandFakes = vi.hoisted(() => ({
  signatureList: vi.fn(),
  signatureCreateFromPngBytes: vi.fn(),
}));
const textStampFakes = vi.hoisted(() => ({ drawTextStamp: vi.fn() }));

vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-fs", () => ({ readFile: () => new Promise(() => undefined) }));
vi.mock("@/lib/textStamp", async (original) => ({
  ...(await original<typeof import("@/lib/textStamp")>()),
  drawTextStamp: textStampFakes.drawTextStamp,
}));

import { useSignatureStore } from "@/stores/signatureStore";
import { useStampForm } from "@/stores/stampFormStore";
import { StampPanel } from "../StampPanel";

const NO_VALUES = { text: null, secondLine: "", hasDate: false, framed: true };

function showPanel(onChoose: (stamp: SignatureRecord) => void = () => undefined) {
  return render(
    <StampPanel
      docId="A:\\docs\\contract.pdf"
      pageCount={1}
      onChoose={onChoose}
      onDeleted={() => undefined}
      onStopPlacing={() => undefined}
    />,
  );
}

/** What the panel gave to the library: name and kind of each stamp. */
function stored(): unknown[] {
  return commandFakes.signatureCreateFromPngBytes.mock.calls.map(([, name, kind]) => [name, kind]);
}

describe("StampPanel", () => {
  beforeEach(() => {
    stubResizeObserver();
    vi.clearAllMocks();
    useSignatureStore.setState({ items: [], loading: false, error: null });
    useStampForm.setState(NO_VALUES);
    commandFakes.signatureList.mockResolvedValue({ status: "ok", data: [PAID, MINE] });
    commandFakes.signatureCreateFromPngBytes.mockResolvedValue({ status: "ok", data: PAID });
    textStampFakes.drawTextStamp.mockResolvedValue(undefined);
    vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation((callback) => {
      callback(new Blob([new Uint8Array([137, 80, 78, 71])], { type: "image/png" }));
    });
  });

  afterEach(async () => {
    vi.useRealTimers();
    await i18n.changeLanguage("en-GB");
  });

  it("lists the saved stamps and no signature, and places the chosen one", async () => {
    const onChoose = vi.fn();
    const user = userEvent.setup();
    showPanel(onChoose);

    await user.click(await screen.findByRole("button", { name: "Place Paid" }));

    expect(onChoose).toHaveBeenCalledWith(PAID);
    expect(screen.queryByRole("button", { name: "Place My name" })).not.toBeInTheDocument();
  });

  it("offers the ready texts in the language of the app", async () => {
    await i18n.changeLanguage("sk");
    showPanel();
    const group = screen.getByRole("group", { name: "Hotové texty" });
    const names = within(group).getAllByRole("button").map((button) => button.textContent);
    expect(names).toEqual(["Schválené", "Zaplatené", "Kópia", "Dôverné"]);
    expect(screen.getByRole("textbox", { name: "Text" })).toHaveValue("Schválené");
  });

  it("makes a stamp from a changed ready text and gives it to the page", async () => {
    const onChoose = vi.fn();
    const user = userEvent.setup();
    showPanel(onChoose);

    await user.click(screen.getByRole("button", { name: "Copy" }));
    await user.type(screen.getByRole("textbox", { name: "Text" }), " 2");
    await user.type(screen.getByRole("textbox", { name: "Second line" }), "Office");
    await user.click(screen.getByRole("button", { name: "Create stamp" }));

    await waitFor(() => expect(onChoose).toHaveBeenCalledWith(PAID));
    expect(stored()).toEqual([["Copy 2, Office", "stamp"]]);
    const sides = textStampFakes.drawTextStamp.mock.calls.map(([, , side]) => side);
    expect(sides.at(-1)).toBe(2000);
  });

  it.each([
    ["no text", "{Backspace}"],
    ["only spaces", "   "],
  ])("makes no stamp from %s and says why", async (_name, typed) => {
    const user = userEvent.setup();
    showPanel();
    const text = screen.getByRole("textbox", { name: "Text" });

    await user.clear(text);
    await user.type(text, `${typed}{Enter}`);

    expect(screen.getByRole("button", { name: "Create stamp" })).toBeDisabled();
    expect(text).toHaveAccessibleDescription("Type a text for the stamp.");
    expect(stored()).toEqual([]);
  });

  // Call 16: the panel stays open over midnight, and the next stamp is one
  // click with the date of its own day.
  it("dates a stamp with the day that it is made", async () => {
    vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 11, 26, 23, 59) });
    const user = userEvent.setup();
    showPanel();
    await user.click(screen.getByRole("checkbox", { name: "Date of today" }));
    const create = screen.getByRole("button", { name: "Create stamp" });
    await user.click(create);
    await waitFor(() => expect(create).toBeEnabled());

    vi.setSystemTime(new Date(2026, 11, 27, 0, 1));
    await user.click(create);

    await waitFor(() => expect(stored()).toHaveLength(2));
    expect(stored()).toEqual([
      ["Approved, 26/12/2026", "stamp"],
      ["Approved, 27/12/2026", "stamp"],
    ]);
  });

  it("keeps the last values while the app runs", async () => {
    const user = userEvent.setup();
    const first = showPanel();
    await user.click(screen.getByRole("button", { name: "Paid" }));
    await user.click(screen.getByRole("checkbox", { name: "Frame" }));
    first.unmount();

    showPanel();

    expect(screen.getByRole("textbox", { name: "Text" })).toHaveValue("Paid");
    expect(screen.getByRole("checkbox", { name: "Frame" })).not.toBeChecked();
  });

  it("says why a stamp was not stored, and can store the next one", async () => {
    commandFakes.signatureCreateFromPngBytes.mockResolvedValueOnce({
      status: "error",
      error: { key: "io_error", data: { detail: "disk_full" } },
    });
    const onChoose = vi.fn();
    const user = userEvent.setup();
    showPanel(onChoose);
    const create = screen.getByRole("button", { name: "Create stamp" });

    await user.click(create);
    expect(await screen.findByRole("alert")).toHaveTextContent("The disk is full.");
    expect(onChoose).not.toHaveBeenCalled();

    await user.click(create);
    await waitFor(() => expect(onChoose).toHaveBeenCalledWith(PAID));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
