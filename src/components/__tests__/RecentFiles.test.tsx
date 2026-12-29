// Plan 177 A6, controller call 12 (spec 6.6): recent files on Home. The real
// open path (`OpenFilesProvider`) runs; only the Rust commands are fakes.
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import type { RecentFile } from "@/stores/recentFilesStore";

const mocks = vi.hoisted(() => ({ navigate: vi.fn(), openDocument: vi.fn() }));

vi.mock("@tanstack/react-router", () => ({ useNavigate: () => mocks.navigate }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({ commands: { openDocument: mocks.openDocument } }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { useAppStore } from "@/stores/appStore";
import { useDocuments } from "@/stores/documentStore";
import { useRecentFiles } from "@/stores/recentFilesStore";
import { OpenFilesProvider } from "../opening/OpenFilesProvider";
import { RecentFiles } from "../RecentFiles";

/** The rows that Rust keeps. `recent_files_remove` takes one out. */
let kept: RecentFile[] = [];

const recent = (path: string): RecentFile => ({
  path,
  display_name: path.split("\\").pop()!,
  last_opened_at: "2026-12-29T08:00:00Z",
});
const numbered = (count: number) =>
  Array.from({ length: count }, (_, i) => recent(`C:\\docs\\file-${i + 1}.pdf`));

async function show(files: RecentFile[]) {
  kept = files;
  render(
    <OpenFilesProvider>
      <main tabIndex={-1}>
        <RecentFiles />
      </main>
    </OpenFilesProvider>,
  );
  await waitFor(() => expect(useRecentFiles.getState().loading).toBe(false));
  if (files.length > 0) await screen.findAllByRole("listitem");
}

const rows = () => screen.queryAllByRole("listitem");
const more = () => screen.queryByRole("button", { name: "Show more" });
const openButton = (row: HTMLElement) => within(row).getAllByRole("button")[0];
const removeButton = (row: HTMLElement) =>
  within(row).getByRole("button", { name: /^Remove from list/ });
const refuse = (key: string, data: unknown = {}) =>
  mocks.openDocument.mockResolvedValue({ status: "error", error: { key, data } });

beforeEach(async () => {
  resetFakeBridge();
  mocks.navigate.mockReset().mockResolvedValue(undefined);
  mocks.openDocument.mockReset().mockImplementation(async (path: string) => ({
    status: "ok",
    data: { path, page_count: 1 },
  }));
  fakeBridge.invokeCommand.mockImplementation(async (command, args) => {
    if (command === "recent_files_list") return kept.slice(0, (args as { limit: number }).limit);
    if (command === "recent_files_remove") {
      kept = kept.filter((file) => file.path !== (args as { path: string }).path);
    }
    return null;
  });
  useRecentFiles.setState({ files: [], loading: false });
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useAppStore.setState({ openLastDocumentAtStart: false });
  await i18n.changeLanguage("en-GB");
});

describe("the list", () => {
  // Rows after each press of "Show more", until the button is gone.
  it.each([
    [3, [3]],
    [4, [4]],
    [5, [4, 5]],
    [16, [4, 16]],
    [24, [4, 16, 24]],
    [30, [4, 16, 24]],
  ])("recent_files_4_then_pages_of_12_max_24: %i files", async (count, pages) => {
    await show(numbered(count));
    const seen = [rows().length];
    while (more()) {
      await userEvent.click(more()!);
      seen.push(rows().length);
    }
    expect(seen).toEqual(pages);
    expect(openButton(rows()[0])).toHaveAccessibleName(/file-1\.pdf/);
  });

  it("says that it is empty", async () => {
    await show([]);
    expect(screen.getByText("No recent files")).toBeInTheDocument();
    expect(more()).toBeNull();
  });

  it("shows the name, the short folder and the whole path as a title", async () => {
    const path = "C:\\Users\\Eva\\Documents\\Zmluvy\\Nájomná zmluva 100% č. 1.pdf";
    await show([recent(path)]);
    const button = openButton(rows()[0]);
    expect(button).toHaveAccessibleName("Nájomná zmluva 100% č. 1.pdf, …\\Documents\\Zmluvy");
    expect(button).toHaveAttribute("title", path);
  });

  it("tells two files with one name apart by the folder", async () => {
    await show([recent("C:\\2025\\Zmluvy\\Januar\\a.pdf"), recent("C:\\2026\\Zmluvy\\Januar\\a.pdf")]);
    const names = rows().map((row) => openButton(row).textContent);
    expect(names[0]).toContain("2025");
    expect(names[1]).toContain("2026");
  });

  it("moves the focus to the first new row after Show more with the keyboard", async () => {
    await show(numbered(24));
    more()!.focus();
    await userEvent.keyboard("{Enter}");
    expect(openButton(rows()[4])).toHaveFocus();
    more()!.focus();
    await userEvent.keyboard(" ");
    expect(openButton(rows()[16])).toHaveFocus();
  });
});

describe("Remove from list", () => {
  it("takes out the row and leaves the file, and says both", async () => {
    await show(numbered(3));
    expect(removeButton(rows()[1])).toHaveTextContent("Remove from list");
    expect(removeButton(rows()[1])).toHaveAccessibleName("Remove from list: file-2.pdf");

    await userEvent.click(removeButton(rows()[1]));

    await waitFor(() => expect(rows()).toHaveLength(2));
    expect(kept.map((file) => file.display_name)).toEqual(["file-1.pdf", "file-3.pdf"]);
    const called = fakeBridge.invokeCommand.mock.calls.map(([command]) => command);
    expect(called).toEqual(["recent_files_list", "recent_files_remove"]);
  });

  it("moves the focus to the next row, then to the row before, then to the page", async () => {
    await show(numbered(3));
    await userEvent.click(removeButton(rows()[1]));
    await waitFor(() => expect(removeButton(rows()[1])).toHaveFocus());
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(rows()).toHaveLength(1));
    expect(removeButton(rows()[0])).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(rows()).toHaveLength(0));
    expect(screen.getByRole("main")).toHaveFocus();
  });
});

describe("a click on a recent file", () => {
  it("opens it through the path of Open PDF", async () => {
    await show(numbered(2));
    await userEvent.click(openButton(rows()[1]));
    await waitFor(() => expect(mocks.navigate).toHaveBeenCalledOnce());
    expect(mocks.openDocument).toHaveBeenCalledExactlyOnceWith("C:\\docs\\file-2.pdf");
    expect(useDocuments.getState().activeDocId).toBe("C:\\docs\\file-2.pdf");
  });

  // The drive is a USB disk that is not connected: Rust gives the same answer
  // as for a deleted file, so the text names both causes.
  it.each(["C:\\docs\\gone.pdf", "E:\\usb\\gone.pdf"])(
    "that is not there says so, keeps the row and offers to remove it: %s",
    async (path) => {
      refuse("file_not_found", { path });
      await show([recent(path), ...numbered(2)]);

      await userEvent.click(openButton(rows()[0]));

      const alert = await screen.findByRole("alert");
      expect(alert).toHaveTextContent(`PDF Editor does not find “gone.pdf” (${path}).`);
      expect(alert).toHaveTextContent(/drive is not connected/);
      expect(mocks.navigate).not.toHaveBeenCalled();
      expect(rows()).toHaveLength(3);
      expect(kept).toHaveLength(3);

      await userEvent.click(within(alert).getByRole("button", { name: "Remove from list" }));

      await waitFor(() => expect(rows()).toHaveLength(2));
      expect(kept.map((file) => file.path)).not.toContain(path);
      expect(screen.queryByRole("alert")).toBeNull();
      expect(screen.getByRole("main")).toHaveFocus();
    },
  );

  it.each([
    ["needs a password", "password_required", {}, /opens only with a password.*Unlock/],
    ["is damaged", "pdf_corrupted", { detail: "no trailer" }, /“file-1\.pdf” did not open.*corrupted.*no trailer/],
  ])("that %s says so and offers no removal", async (_name, key, data, text) => {
    refuse(key, data);
    await show(numbered(1));

    await userEvent.click(openButton(rows()[0]));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(text);
    expect(within(alert).queryByRole("button", { name: "Remove from list" })).toBeNull();
    expect(mocks.navigate).not.toHaveBeenCalled();
  });

  it("closes the message with the X and leaves the row", async () => {
    refuse("file_not_found", { path: "C:\\docs\\file-1.pdf" });
    await show(numbered(1));
    await userEvent.click(openButton(rows()[0]));
    const alert = await screen.findByRole("alert");
    await userEvent.click(within(alert).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(rows()).toHaveLength(1);
  });
});
