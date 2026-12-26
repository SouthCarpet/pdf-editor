// Oracle: plan 177 A5, controller calls 9 and 20: one dialog for a signature
// and a stamp, the choice only for a white border, and the last position of
// the slider wins.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import "@/i18n";
import { stubResizeObserver } from "@/test/resizeObserver";
import type { PictureBackground, SignatureRecord } from "@/bindings";

const commandFakes = vi.hoisted(() => ({
  pictureOpen: vi.fn(),
  pictureWithoutWhite: vi.fn(),
  signatureImport: vi.fn(),
}));

vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

import { useSignatureStore } from "@/stores/signatureStore";
import { PictureDialog } from "../PictureDialog";

const PATH = "A:\\photos\\Company stamp.jpg";
const STORED: SignatureRecord = {
  id: "stored",
  name: "Company stamp",
  kind: "stamp",
  file_path: "A:\\signatures\\stored.png",
  width: 800,
  height: 400,
};

function opens(background: PictureBackground) {
  commandFakes.pictureOpen.mockResolvedValue({
    status: "ok",
    data: { name: "Company stamp", preview: [1], background },
  });
}

function fails(command: { mockResolvedValue: (value: unknown) => void }, key: string) {
  command.mockResolvedValue({ status: "error", error: { key, data: {} } });
}

function showDialog() {
  const onStored = vi.fn();
  const onClose = vi.fn();
  const view = render(
    <PictureDialog path={PATH} kind="stamp" onStored={onStored} onClose={onClose} />,
  );
  return { user: userEvent.setup(), onStored, onClose, ...view };
}

/** The bytes that the preview shows. */
function shownBytes(): number[] {
  const source = screen.getByRole("img", { name: "Preview of the picture" }).getAttribute("src");
  return Array.from(atob(source?.split(",")[1] ?? ""), (letter) => letter.charCodeAt(0));
}

const removeWhite = () => screen.findByRole("checkbox", { name: "Remove white background" });

describe("PictureDialog", () => {
  beforeEach(() => {
    stubResizeObserver();
    vi.clearAllMocks();
    useSignatureStore.setState({ items: [], loading: false, error: null });
    commandFakes.signatureImport.mockResolvedValue({ status: "ok", data: STORED });
    commandFakes.pictureWithoutWhite.mockResolvedValue({
      status: "ok",
      data: { png: [30], empty: false },
    });
  });

  it("stores the picture without its white, with the shown tolerance", async () => {
    opens("white");
    const { user, onStored } = showDialog();
    expect(await removeWhite()).toBeChecked();
    await waitFor(() => expect(shownBytes()).toEqual([30]));

    screen.getByRole("slider", { name: "Tolerance" }).focus();
    await user.keyboard("{ArrowRight}");
    await user.click(screen.getByRole("button", { name: "Save as stamp" }));

    await waitFor(() => expect(onStored).toHaveBeenCalledWith(STORED));
    expect(commandFakes.signatureImport).toHaveBeenCalledWith(PATH, "Company stamp", "stamp", 31);
    expect(useSignatureStore.getState().items).toEqual([STORED]);
  });

  it("keeps the white when the user takes the choice off", async () => {
    opens("white");
    const { user } = showDialog();
    await user.click(await removeWhite());
    expect(shownBytes()).toEqual([1]);
    expect(screen.queryByRole("slider")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save as stamp" }));
    expect(commandFakes.signatureImport).toHaveBeenCalledWith(PATH, "Company stamp", "stamp", null);
  });

  it.each([
    ["other", "This works only when most of the border of the picture is white or near white."],
    ["transparent", "This picture already has a transparent background."],
  ] as const)("does not offer the choice for the background %s and says why", async (kind, why) => {
    opens(kind);
    const { user } = showDialog();
    const choice = await removeWhite();
    expect(choice).toBeDisabled();
    expect(choice).not.toBeChecked();
    expect(choice).toHaveAccessibleDescription(why);
    await user.click(screen.getByRole("button", { name: "Save as stamp" }));
    expect(commandFakes.signatureImport).toHaveBeenCalledWith(PATH, "Company stamp", "stamp", null);
    expect(commandFakes.pictureWithoutWhite).not.toHaveBeenCalled();
  });

  it("shows the last position of the slider when the answers come late", async () => {
    opens("white");
    const answers = new Map<number, (png: number[]) => void>();
    commandFakes.pictureWithoutWhite.mockImplementation(
      (_preview: number[], tolerance: number) =>
        new Promise((resolve) => {
          answers.set(tolerance, (png) => resolve({ status: "ok", data: { png, empty: false } }));
        }),
    );
    const { user } = showDialog();
    await removeWhite();
    screen.getByRole("slider", { name: "Tolerance" }).focus();
    await user.keyboard("{ArrowRight}{ArrowRight}");
    expect([...answers.keys()]).toEqual([30, 31, 32]);

    await act(async () => answers.get(32)?.([32]));
    expect(shownBytes()).toEqual([32]);
    await act(async () => answers.get(31)?.([31]));
    await act(async () => answers.get(30)?.([30]));

    expect(shownBytes()).toEqual([32]);
  });

  it("says that the tolerance left nothing", async () => {
    opens("white");
    commandFakes.pictureWithoutWhite.mockResolvedValue({
      status: "ok",
      data: { png: [1], empty: true },
    });
    fails(commandFakes.signatureImport, "picture_empty");
    const { user, onStored } = showDialog();
    expect(await screen.findByRole("status")).toHaveTextContent("Nothing is left in the preview.");

    await user.click(screen.getByRole("button", { name: "Save as stamp" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Nothing of this picture is left");
    expect(onStored).not.toHaveBeenCalled();
    expect(useSignatureStore.getState().items).toEqual([]);
  });

  it.each([
    ["picture_format", "This file is not a PNG, JPEG, BMP or WebP picture."],
    ["picture_too_large", "This picture is too large."],
    ["picture_damaged", "This picture file is damaged"],
  ])("says in plain words why a file cannot be used: %s", async (key, text) => {
    fails(commandFakes.pictureOpen, key);
    showDialog();
    expect(await screen.findByRole("alert")).toHaveTextContent(text);
    expect(screen.getByRole("button", { name: "Save as stamp" })).toBeDisabled();
  });

  it("does nothing more when the tab closes while the app works", async () => {
    let open: (value: unknown) => void = () => undefined;
    commandFakes.pictureOpen.mockReturnValue(new Promise((resolve) => (open = resolve)));
    const errors = vi.spyOn(console, "error");
    const { unmount } = showDialog();
    unmount();
    await act(async () =>
      open({ status: "ok", data: { name: "x", preview: [1], background: "white" } }),
    );
    expect(commandFakes.pictureWithoutWhite).not.toHaveBeenCalled();
    expect(errors).not.toHaveBeenCalled();
  });
});
