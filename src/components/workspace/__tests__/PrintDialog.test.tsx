import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { commands } from "@/bindings";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";
import { PRINT_DPI, PrintDialog } from "../PrintDialog";

vi.mock("@tauri-apps/api/path", () => ({
  tempDir: vi.fn(),
  join: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-fs", () => ({
  readFile: vi.fn(),
  remove: vi.fn(),
}));
vi.mock("@/bindings", () => ({
  commands: { renderPageThumbnail: vi.fn() },
}));
vi.mock("@/lib/documentSave", () => ({
  writePendingAnnotationsCopy: vi.fn(),
}));

describe("PrintDialog", () => {
  beforeEach(async () => {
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
    vi.mocked(commands.renderPageThumbnail).mockResolvedValue({
      status: "error",
      error: { key: "internal", data: { message: "stop after the first page" } },
    } as never);
    render(<PrintDialog open path={opened} pageCount={1} onOpenChange={vi.fn()} />);

    fireEvent.click(await screen.findByRole("radio", { name: i18n.t("workspace:print.original") }));
    fireEvent.click(screen.getByRole("button", { name: "Tlačiť" }));

    await vi.waitFor(() => expect(commands.renderPageThumbnail).toHaveBeenCalled());
    expect(commands.renderPageThumbnail).toHaveBeenCalledWith(saved, 0, PRINT_DPI);
  });
});
