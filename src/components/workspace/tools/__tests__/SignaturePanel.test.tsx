import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import "@/i18n";
import { stubResizeObserver } from "@/test/resizeObserver";
import type { SignatureRecord } from "@/bindings";

const SAVED: SignatureRecord = {
  id: "saved-signature",
  name: "Môj podpis",
  kind: "signature",
  file_path: "A:\\signatures\\saved-signature.png",
  width: 300,
  height: 100,
};

const commandFakes = vi.hoisted(() => ({
  signatureList: vi.fn(),
  signatureImport: vi.fn(),
  pictureOpen: vi.fn(),
  signatureCreateFromPngBytes: vi.fn(),
  signatureRename: vi.fn(),
  signatureDelete: vi.fn(),
}));
const dialogFakes = vi.hoisted(() => ({ open: vi.fn() }));
const fsFakes = vi.hoisted(() => ({ readFile: vi.fn() }));

vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@tauri-apps/plugin-dialog", () => dialogFakes);
vi.mock("@tauri-apps/plugin-fs", () => fsFakes);

import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { useSignatureStore } from "@/stores/signatureStore";
import { SignaturePanel } from "../SignaturePanel";

describe("SignaturePanel", () => {
  beforeEach(() => {
    stubResizeObserver();
    vi.restoreAllMocks();
    useSignatureStore.setState({ items: [], loading: false, error: null });
    useAnnotations.setState({ byDoc: {} });
    useDocuments.setState({ documents: new Map() });
    commandFakes.signatureList.mockReset();
    commandFakes.signatureImport.mockReset();
    commandFakes.signatureCreateFromPngBytes.mockReset();
    commandFakes.signatureRename.mockReset();
    commandFakes.signatureDelete.mockReset();
    dialogFakes.open.mockReset();
    fsFakes.readFile.mockReset();
    commandFakes.signatureList.mockResolvedValue({ status: "ok", data: [SAVED] });
    commandFakes.signatureDelete.mockResolvedValue({ status: "ok", data: null });
    fsFakes.readFile.mockImplementation(() => new Promise(() => undefined));
  });

  it("loads saved signatures and chooses one through its visible button", async () => {
    const onChoose = vi.fn();
    const user = userEvent.setup();
    render(<SignaturePanel onChoose={onChoose} onDeleted={() => undefined} />);
    const place = await screen.findByRole("button", { name: "Place Môj podpis" });

    await user.click(place);

    expect(onChoose).toHaveBeenCalledWith(SAVED);
  });

  it("stores a picked picture as a signature and selects it", async () => {
    const imported = { ...SAVED, id: "imported", name: "Podpis" };
    dialogFakes.open.mockResolvedValue("A:\\images\\podpis.jpg");
    commandFakes.pictureOpen.mockResolvedValue({
      status: "ok",
      data: { name: "podpis", preview: [1], background: "other" },
    });
    commandFakes.signatureImport.mockResolvedValue({ status: "ok", data: imported });
    const onChoose = vi.fn();
    const user = userEvent.setup();
    render(<SignaturePanel onChoose={onChoose} onDeleted={() => undefined} />);

    await user.click(screen.getByRole("button", { name: "Upload image" }));
    const name = await screen.findByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Podpis");
    await user.click(screen.getByRole("button", { name: "Save as signature" }));

    await waitFor(() => expect(onChoose).toHaveBeenCalledWith(imported));
    expect(commandFakes.signatureImport).toHaveBeenCalledWith(
      "A:\\images\\podpis.jpg",
      "Podpis",
      "signature",
      null,
    );
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("asks for confirmation before deleting a saved signature", async () => {
    // K4 carried item: the in-app dialog names the item. Cancel is safe.
    const nativeConfirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    const user = userEvent.setup();
    render(<SignaturePanel onChoose={() => undefined} onDeleted={() => undefined} />);
    const remove = await screen.findByRole("button", { name: "Delete Môj podpis" });

    await user.click(remove);

    expect(screen.getByRole("dialog")).toHaveTextContent('Delete the saved picture “Môj podpis”?');
    expect(commandFakes.signatureDelete).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await user.click(remove);
    await user.click(screen.getByRole("button", { name: /^Delete$/ }));
    await waitFor(() => expect(commandFakes.signatureDelete).toHaveBeenCalledWith(SAVED.id));
    expect(nativeConfirm).not.toHaveBeenCalled();
  });

  function openDocumentWithStamp(imagePath: string) {
    const path = "A:\\docs\\Contract.pdf";
    useDocuments.getState().add({ id: path, path, pageCount: 1, dirty: true });
    useAnnotations.getState().add(path, {
      type: "stamp",
      page: 0,
      rect: [0, 0, 10, 10],
      image_path: imagePath,
      rotation: 0,
      scale: 1,
      opacity: null,
    });
  }

  it("does not delete a picture that an unsaved item uses, and says why", async () => {
    openDocumentWithStamp(SAVED.file_path);
    const user = userEvent.setup();
    render(<SignaturePanel onChoose={() => undefined} onDeleted={() => undefined} />);

    await user.click(await screen.findByRole("button", { name: "Delete Môj podpis" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(
      "“Môj podpis” is part of the unsaved work in Contract.pdf.",
    );
    expect(commandFakes.signatureDelete).not.toHaveBeenCalled();
  });

  it("deletes a picture while an unsaved item uses another one", async () => {
    openDocumentWithStamp("A:\\signatures\\another.png");
    const onDeleted = vi.fn();
    const user = userEvent.setup();
    render(<SignaturePanel onChoose={() => undefined} onDeleted={onDeleted} />);

    await user.click(await screen.findByRole("button", { name: "Delete Môj podpis" }));
    await user.click(screen.getByRole("button", { name: /^Delete$/ }));

    await waitFor(() => expect(onDeleted).toHaveBeenCalledWith(SAVED));
    expect(screen.queryByRole("button", { name: "Place Môj podpis" })).not.toBeInTheDocument();
  });

  it("lists no stamp", async () => {
    const stamp: SignatureRecord = { ...SAVED, id: "stamp", name: "Approved", kind: "stamp" };
    commandFakes.signatureList.mockResolvedValue({ status: "ok", data: [stamp, SAVED] });
    render(<SignaturePanel onChoose={() => undefined} onDeleted={() => undefined} />);

    expect(await screen.findByRole("button", { name: "Place Môj podpis" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Place Approved" })).not.toBeInTheDocument();
  });

  it("rasterises a named drawing at two-times resolution and saves PNG bytes", async () => {
    const context = {
      setTransform: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      stroke: vi.fn(),
      save: vi.fn(),
      clearRect: vi.fn(),
      restore: vi.fn(),
    };
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(
      context as unknown as CanvasRenderingContext2D,
    );
    vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation((callback) => {
      callback(new Blob([new Uint8Array([137, 80, 78, 71])], { type: "image/png" }));
    });
    commandFakes.signatureCreateFromPngBytes.mockResolvedValue({ status: "ok", data: SAVED });
    const user = userEvent.setup();
    render(<SignaturePanel onChoose={() => undefined} onDeleted={() => undefined} />);

    await user.click(screen.getByRole("button", { name: "Draw" }));
    const canvas = screen.getByLabelText("Signature drawing area") as HTMLCanvasElement;
    await user.type(screen.getByLabelText("Signature name"), "Invoices");
    await user.click(screen.getByRole("button", { name: "Save as signature" }));

    expect(canvas.width).toBe(960);
    expect(canvas.height).toBe(360);
    expect(context.setTransform).toHaveBeenCalledWith(2, 0, 0, 2, 0, 0);
    await waitFor(() =>
      expect(commandFakes.signatureCreateFromPngBytes).toHaveBeenCalledWith(
        [137, 80, 78, 71],
        "Invoices",
        "signature",
      ),
    );
  });

  /** Opens the drawing dialog on a canvas that records its context. */
  async function openDrawing() {
    const context = {
      setTransform: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      stroke: vi.fn(),
      strokeStyle: "",
    };
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(
      context as unknown as CanvasRenderingContext2D,
    );
    vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation((callback) => {
      callback(new Blob([new Uint8Array([137, 80, 78, 71])], { type: "image/png" }));
    });
    const user = userEvent.setup();
    render(<SignaturePanel onChoose={() => undefined} onDeleted={() => undefined} />);
    await user.click(screen.getByRole("button", { name: "Draw" }));
    const canvas = screen.getByLabelText("Signature drawing area");
    // jsdom does not implement the Pointer Capture API.
    canvas.setPointerCapture = vi.fn();
    return { user, canvas, context };
  }

  // Oracle: spec 6.5 and controller call 8. In the dark theme the token
  // `--color-text` is light, and a light pen on white paper shows nothing.
  it("pen_colour_not_from_theme_token", async () => {
    document.documentElement.style.setProperty("--color-text", "#fafafa");
    document.documentElement.style.setProperty("--color-accent", "#aaccff");
    try {
      const { user, canvas, context } = await openDrawing();
      expect(canvas).toHaveClass("page-white");

      fireEvent.pointerDown(canvas, { clientX: 10, clientY: 10 });
      expect(context.strokeStyle).toBe("#111827");

      await user.click(screen.getByRole("button", { name: "Pick Pen colour" }));
      const hex = screen.getByRole("textbox", { name: "HEX code" });
      await user.clear(hex);
      await user.type(hex, "#1d4ed8{Enter}");
      fireEvent.pointerDown(canvas, { clientX: 20, clientY: 10 });
      expect(context.strokeStyle).toBe("#1d4ed8");
    } finally {
      document.documentElement.removeAttribute("style");
    }
  });

  it("says in the dialog why a drawing was not saved, and saves the next one", async () => {
    commandFakes.signatureCreateFromPngBytes
      .mockResolvedValueOnce({
        status: "error",
        error: { key: "io_error", data: { detail: "disk_full" } },
      })
      .mockResolvedValue({ status: "ok", data: SAVED });
    const { user } = await openDrawing();
    await user.type(screen.getByLabelText("Signature name"), "Invoices");
    const save = screen.getByRole("button", { name: "Save as signature" });

    await user.click(save);
    expect(await within(screen.getByRole("dialog")).findByRole("alert")).toHaveTextContent(
      "The disk is full.",
    );

    await user.click(save);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Draw" }));
    expect(screen.getByRole("button", { name: "Save as signature" })).toBeEnabled();
  });
});
