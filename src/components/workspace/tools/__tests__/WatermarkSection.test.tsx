// Oracle: plan 177 A5, controller call 19 and the state table of part S.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import "@/i18n";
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

const commandFakes = vi.hoisted(() => ({
  signatureList: vi.fn(),
  signatureDelete: vi.fn(),
}));
const watermarkFakes = vi.hoisted(() => ({ putWatermark: vi.fn() }));

vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-fs", () => ({ readFile: () => new Promise(() => undefined) }));
vi.mock("@/lib/textStamp", async (original) => ({
  ...(await original<typeof import("@/lib/textStamp")>()),
  drawTextStamp: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("@/lib/watermark", () => watermarkFakes);

import { useSignatureStore } from "@/stores/signatureStore";
import { StampPanel } from "../StampPanel";

const DOC = "A:\\docs\\contract.pdf";

describe("the watermark in the stamp panel", () => {
  const onChoose = vi.fn();
  const onStopPlacing = vi.fn();

  beforeEach(() => {
    stubResizeObserver();
    vi.clearAllMocks();
    useSignatureStore.setState({ items: [], loading: false, error: null });
    commandFakes.signatureList.mockResolvedValue({ status: "ok", data: [PAID] });
    commandFakes.signatureDelete.mockResolvedValue({ status: "ok", data: null });
    watermarkFakes.putWatermark.mockResolvedValue({ outcome: "saved" });
  });

  /** The panel for a document of 7 pages, with "On all pages" on. */
  async function showWatermark() {
    const user = userEvent.setup();
    render(
      <StampPanel
        docId={DOC}
        pageCount={7}
        onChoose={onChoose}
        onDeleted={() => undefined}
        onStopPlacing={onStopPlacing}
      />,
    );
    await user.click(screen.getByRole("radio", { name: "On all pages" }));
    return user;
  }

  const putButton = () => screen.getByRole("button", { name: "Put on the pages" });
  const pagesField = () => screen.getByRole("textbox", { name: "Pages" });

  it("starts with 25 %, diagonal, on every page", async () => {
    const user = await showWatermark();
    await user.click(await screen.findByRole("button", { name: "Choose Paid" }));
    await user.click(putButton());

    expect(watermarkFakes.putWatermark).toHaveBeenCalledWith(DOC, {
      picture: PAID.file_path,
      place: { spot: "middle", width: 0.8, angle: 45 },
      pages: null,
      opacity: 0.25,
    });
    expect(onChoose).not.toHaveBeenCalled();
  });

  it("takes the pages, the angle and the opacity that the user sets", async () => {
    const user = await showWatermark();
    await user.click(await screen.findByRole("button", { name: "Choose Paid" }));
    await user.click(screen.getByRole("checkbox", { name: "Diagonal" }));
    await user.type(pagesField(), "1,5-7");
    screen.getByRole("slider", { name: "Opacity" }).focus();
    await user.keyboard("{ArrowRight}");
    await user.click(putButton());

    expect(watermarkFakes.putWatermark).toHaveBeenCalledWith(
      DOC,
      expect.objectContaining({
        place: { spot: "middle", width: 0.8, angle: 0 },
        pages: [1, 5, 6, 7],
        opacity: 0.3,
      }),
    );
  });

  it.each(["8", "0", "abc", ","])("does not run for the pages %s", async (typed) => {
    const user = await showWatermark();
    await user.click(await screen.findByRole("button", { name: "Choose Paid" }));
    await user.type(pagesField(), typed);

    expect(pagesField()).toHaveAccessibleDescription(
      "Enter page numbers from 1 to 7, for example 1,3,5-7.",
    );
    expect(putButton()).toBeDisabled();
  });

  it("needs a stamp, and forgets the one that the user deletes", async () => {
    const user = await showWatermark();
    expect(putButton()).toBeDisabled();
    expect(screen.getByText("Choose a stamp first.")).toBeVisible();

    await user.click(await screen.findByRole("button", { name: "Choose Paid" }));
    expect(screen.getByRole("button", { name: "Choose Paid" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(putButton()).toBeEnabled();

    await user.click(screen.getByRole("button", { name: "Delete Paid" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(putButton()).toBeDisabled());
  });

  it("stops a stamp that waits for a click on the page", async () => {
    await showWatermark();
    expect(onStopPlacing).toHaveBeenCalledTimes(1);
  });

  it("says why the file was not saved, and lets the user try again", async () => {
    watermarkFakes.putWatermark.mockResolvedValueOnce({
      outcome: "failed",
      error: { key: "io_error", data: { detail: "disk_full" } },
    });
    const user = await showWatermark();
    await user.click(await screen.findByRole("button", { name: "Choose Paid" }));
    await user.click(putButton());
    expect(await screen.findByRole("alert")).toHaveTextContent("PDF not saved. The disk is full.");

    await user.click(putButton());
    await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
  });
});
