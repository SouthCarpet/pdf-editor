import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { commands } from "@/bindings";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";
import { writePendingAnnotationsCopy } from "@/lib/documentSave";
import { PRINT_DPI, PrintDialog } from "../PrintDialog";

vi.mock("@tauri-apps/plugin-fs", () => ({
  readFile: vi.fn(),
  remove: vi.fn(),
}));
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (value: unknown) => void = () => undefined;
  },
}));
vi.mock("@/bindings", () => ({
  commands: {
    renderPagesCmd: vi.fn(),
    cancelJob: vi.fn(),
    workFilePath: vi.fn(),
    deleteWorkFiles: vi.fn(),
  },
}));
vi.mock("@/lib/documentSave", () => ({
  writePendingAnnotationsCopy: vi.fn(),
}));

const STOP_AT_THE_PICTURES = {
  status: "error",
  error: { key: "internal", data: { message: "stop at the pictures" } },
} as never;
const CANCELLED = { status: "error", error: { key: "cancelled" } } as never;

describe("PrintDialog", () => {
  beforeEach(async () => {
    vi.clearAllMocks();
    await i18n.changeLanguage("sk");
  });

  // Oracle: T4.4 R1/R6 forbids printing without an open document.
  it("disables the primary print action when no document is open", async () => {
    render(
      <PrintDialog
        open
        path=""
        pageCount={0}
        disabled
        onOpenChange={vi.fn()}
      />,
    );

    expect(await screen.findByRole("button", { name: "Tlačiť" })).toBeDisabled();
  });

  // Oracle: direction 1 has no vector route and must not fake the switch.
  it("shows print-as-image as always on and disabled", async () => {
    render(
      <PrintDialog
        open
        path="A:\\docs\\a.pdf"
        pageCount={1}
        onOpenChange={vi.fn()}
      />,
    );

    const imageSwitch = await screen.findByRole("switch", { name: "Tlačiť ako obrázok" });
    expect(imageSwitch).toHaveAttribute("aria-checked", "true");
    expect(imageSwitch).toBeDisabled();
  });

  // Plan 177 A1, fix round 1, finding 4: after a save as, the tab shows the
  // saved file. "Original only" prints that file without the pending fills,
  // never the file that the tab was opened with (it can hold text that a
  // redaction removed from the saved file).
  it("prints the shown file for Original only after a save as", async () => {
    const opened = "A:\\docs\\a.pdf";
    const saved = "A:\\docs\\a.redacted.pdf";
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: opened, path: opened, pageCount: 1, dirty: false });
    useDocuments.getState().setSavedPath(opened, saved);
    vi.mocked(commands.renderPagesCmd).mockResolvedValue(STOP_AT_THE_PICTURES);
    render(<PrintDialog open path={opened} pageCount={1} onOpenChange={vi.fn()} />);

    fireEvent.click(await screen.findByRole("radio", { name: i18n.t("workspace:print.original") }));
    fireEvent.click(screen.getByRole("button", { name: "Tlačiť" }));

    await vi.waitFor(() => expect(commands.renderPagesCmd).toHaveBeenCalled());
    expect(commands.renderPagesCmd).toHaveBeenCalledWith(
      expect.objectContaining({ path: saved, pages: 1, dpi: PRINT_DPI }),
      expect.anything(),
    );
  });

  // Plan 177 A1, fix round 2, finding 6: the copy with the fills is a work
  // file of the app, never a file in the OS temp folder. The print renders
  // that work file, and the dialog deletes it when the print ends (here the
  // pictures fail, so the print ends before the window of Windows).
  it("writes the copy with the fills into a work file and deletes it after the print", async () => {
    const doc = "A:\\docs\\a.pdf";
    const workFile = "C:\\Users\\me\\AppData\\Roaming\\PdfEditor\\data\\work\\print-1.pdf";
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 1, dirty: true });
    vi.mocked(commands.workFilePath).mockResolvedValue({ status: "ok", data: workFile });
    vi.mocked(commands.deleteWorkFiles).mockResolvedValue({ status: "ok", data: null });
    vi.mocked(writePendingAnnotationsCopy).mockResolvedValue({ ok: true, value: [] });
    vi.mocked(commands.renderPagesCmd).mockResolvedValue(STOP_AT_THE_PICTURES);
    render(<PrintDialog open path={doc} pageCount={1} onOpenChange={vi.fn()} />);

    fireEvent.click(await screen.findByRole("radio", { name: i18n.t("workspace:print.filled") }));
    fireEvent.click(screen.getByRole("button", { name: "Tlačiť" }));

    await vi.waitFor(() => expect(commands.deleteWorkFiles).toHaveBeenCalled());
    expect(commands.workFilePath).toHaveBeenCalledWith("print");
    expect(writePendingAnnotationsCopy).toHaveBeenCalledWith(doc, workFile);
    expect(commands.renderPagesCmd).toHaveBeenCalledWith(
      expect.objectContaining({ path: workFile, pages: 1, dpi: PRINT_DPI }),
      expect.anything(),
    );
    expect(commands.deleteWorkFiles).toHaveBeenCalledWith([workFile]);
  });

  // Plan 177 A6, call 3: all pages come from one call, so Stop has to end the
  // work in Rust, and the count of the pages comes over the channel.
  it("stops the drawing of the pages and says that the print was cancelled", async () => {
    const doc = "A:\\docs\\a.pdf";
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 12, dirty: false });
    let stop: (answer: never) => void = () => undefined;
    vi.mocked(commands.renderPagesCmd).mockReturnValue(
      new Promise((resolve) => {
        stop = resolve;
      }),
    );
    vi.mocked(commands.cancelJob).mockImplementation(async () => {
      stop(CANCELLED);
      return { status: "ok", data: null } as never;
    });
    const onOpenChange = vi.fn();
    render(<PrintDialog open path={doc} pageCount={12} onOpenChange={onOpenChange} />);
    fireEvent.click(await screen.findByRole("radio", { name: i18n.t("workspace:print.original") }));
    fireEvent.click(screen.getByRole("button", { name: "Tlačiť" }));
    await vi.waitFor(() => expect(commands.renderPagesCmd).toHaveBeenCalled());
    const [args, channel] = vi.mocked(commands.renderPagesCmd).mock.calls[0]!;

    act(() => channel.onmessage(3));
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "25");
    fireEvent.click(screen.getByRole("button", { name: i18n.t("workspace:print.stop") }));

    expect(await screen.findByText(i18n.t("workspace:print.cancelled"))).toBeInTheDocument();
    expect(commands.cancelJob).toHaveBeenCalledWith(args.job_id);
    expect(onOpenChange).not.toHaveBeenCalled();
  });
});
