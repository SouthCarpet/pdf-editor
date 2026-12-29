// Plan 050 task D2-UX-2 (R2, R3, R5): the unsaved-changes close guard.
//
// Covers: the window listener vetoes a close only while something is
// unsaved, opens the dialog when it does, and each of the three actions -
// Save runs the existing annotations save flow then re-asks the window to
// close, Discard clears state and re-asks, Cancel leaves everything
// untouched. A document whose only unsaved work is a text draft cannot be
// saved from here, so Save keeps the dialog open with a hint.
import { describe, it, expect, vi, beforeEach } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { createOrganizeState, reverse } from "@/components/workspace/tools/organizeModel";
import { useOrganizeStore } from "@/stores/organizeStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { useFilledFields } from "@/stores/filledFieldsStore";
import { hasDirtyFormDraft, useFormDrafts, type FormPlace } from "@/stores/formDraftStore";
import { useUpdateStore } from "@/stores/updateStore";
import { CloseGuardDialog } from "../CloseGuardDialog";

const DOC_A = "A:\\docs\\a.pdf";
const DOC_B = "A:\\docs\\b.pdf";
const OUTPUT_PATH = "A:\\docs\\a.annotated.pdf";
const PLACE: FormPlace = { kind: "text", page_index: 0, rect: [36, 700, 240, 724] };

const NOTE: Annotation = {
  type: "note",
  page: 0,
  x: 0,
  y: 0,
  contents: "hi",
  icon: "comment",
  color: [0, 0, 0],
};

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const commandFakes = vi.hoisted(() => ({
  applyAnnotationsCmd: vi.fn(),
  autosaveDelete: vi.fn(),
  readFormFieldsCmd: vi.fn(),
  setFormValuesCmd: vi.fn(),
  downloadUpdate: vi.fn(),
  workFilePath: vi.fn(async (label: string) => ({ status: "ok", data: `C:\\work\\${label}.pdf` })),
  saveDocument: vi.fn(async () => ({ status: "ok", data: null })),
  deleteWorkFiles: vi.fn(async () => ({ status: "ok", data: null })),
}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

// Plan 177 A1, fix round 1: each save step writes into a work file, and one
// `saveDocument(work, target)` replaces the target.
const work = (label: string) => `C:\\work\\${label}.pdf`;

// The vendor window module is mocked, not `@/tauri/windowClose` - so the
// real wiring (veto only while dirty, re-ask to close after a decision) is
// what these tests exercise.
const tauriWindow = vi.hoisted(() => ({
  handler: null as null | ((event: { preventDefault: () => void }) => void),
  close: vi.fn(async () => {}),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    onCloseRequested: vi.fn(async (cb: (event: { preventDefault: () => void }) => void) => {
      tauriWindow.handler = cb;
      return () => {
        tauriWindow.handler = null;
      };
    }),
    close: tauriWindow.close,
  }),
}));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";

describe("CloseGuardDialog - window scope", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    vi.clearAllMocks();
    resetFakeBridge();
    tauriWindow.handler = null;
    tauriWindow.close.mockClear();
    commandFakes.applyAnnotationsCmd.mockResolvedValue({ status: "ok", data: [] });
    commandFakes.autosaveDelete.mockResolvedValue({ status: "ok", data: null });
    commandFakes.readFormFieldsCmd.mockResolvedValue({
      status: "ok",
      data: [
        {
          id: "10:0",
          name: "Applicant",
          kind: "text",
          value: "Alice",
          page_index: 0,
          rect: [36, 700, 240, 724],
          options: [],
          read_only: false,
          required: true,
        },
      ],
    });
    commandFakes.setFormValuesCmd.mockResolvedValue({ status: "ok", data: null });
    useFormDrafts.setState({ byDoc: {} });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useCloseGuard.setState({ pending: null });
    useFilledFields.setState({ byDoc: {} });
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
  });

  // Oracle: 119-K5 finding 5. Save leads; Discard keeps its danger meaning
  // without a second solid ink block in the same close dialog.
  it("has one solid Save action and an outlined destructive Discard action", () => {
    void useCloseGuard.getState().request("tab", [DOC_A]);
    render(<CloseGuardDialog />);
    expect(screen.getByRole("button", { name: "Uložiť a pokračovať" })).toHaveClass("k-btn-primary");
    expect(screen.getByRole("button", { name: "Pokračovať bez uloženia" })).toHaveClass(
      "k-btn-secondary", "enabled:text-[var(--color-danger)]",
    );
    expect(document.querySelectorAll(".k-btn-primary, .k-btn-danger")).toHaveLength(1);
  });

  /** Fires one OS close request and reports whether it was vetoed. */
  async function triggerClose() {
    await waitFor(() => expect(tauriWindow.handler).not.toBeNull());
    const preventDefault = vi.fn();
    await tauriWindow.handler!({ preventDefault });
    return preventDefault;
  }

  it("does not veto the close when no document has unsaved work", async () => {
    render(<CloseGuardDialog />);
    const preventDefault = await triggerClose();
    expect(preventDefault).not.toHaveBeenCalled();
    expect(tauriWindow.close).not.toHaveBeenCalled();
    expect(screen.queryByText("Zavrieť PDF Editor?")).toBeNull();
  });

  // Oracle: E1 item 7. An empty own field is unsaved work, even without a
  // typed value or a document dirty flag. Window close must ask first.
  it("asks before closing a document with only a pending own field", async () => {
    useAnnotations.getState().add(DOC_A, {
      type: "form_field", page: 0, rect: [100, 650, 240, 672], name: "Own",
      kind: "text", multiline: false, font_size: 0,
    });
    render(<CloseGuardDialog />);
    const prevented = await triggerClose();
    expect(prevented).toHaveBeenCalledOnce();
    expect(await screen.findByText("Zavrieť PDF Editor?")).toBeInTheDocument();
    expect(tauriWindow.close).not.toHaveBeenCalled();
  });

  it("shows the dialog, naming the dirty document, instead of closing", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    render(<CloseGuardDialog />);
    const preventDefault = await triggerClose();
    expect(preventDefault).toHaveBeenCalledTimes(1);
    expect(tauriWindow.close).not.toHaveBeenCalled();
    expect(await screen.findByText("Zavrieť PDF Editor?")).toBeInTheDocument();
    expect(screen.getByText(/a\.pdf/)).toBeInTheDocument();
    // F7 regression: the dialog's own X close button used the English
    // default ("Close") regardless of the active locale.
    expect(screen.getByRole("button", { name: "Zavrieť" })).toBeInTheDocument();
  });

  it("Zrušiť closes the dialog and leaves the window open and the work intact", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Zrušiť" }));

    expect(tauriWindow.close).not.toHaveBeenCalled();
    expect(screen.queryByText("Zavrieť PDF Editor?")).toBeNull();
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(1);
  });

  it("Pokračovať bez uloženia discards the pending annotation and closes", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Pokračovať bez uloženia" }));

    expect(fakeBridge.pickSavePath).not.toHaveBeenCalled();
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(0);
    await waitFor(() => expect(tauriWindow.close).toHaveBeenCalledTimes(1));
  });

  it("Pokračovať bez uloženia deletes the autosave row before the document closes", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Pokračovať bez uloženia" }));

    await waitFor(() => expect(commandFakes.autosaveDelete).toHaveBeenCalledWith(DOC_A));
    await waitFor(() => expect(tauriWindow.close).toHaveBeenCalledTimes(1));
    const deleteOrder = commandFakes.autosaveDelete.mock.invocationCallOrder[0];
    const closeOrder = tauriWindow.close.mock.invocationCallOrder[0];
    expect(deleteOrder).toBeLessThan(closeOrder);
  });

  it("Uložiť a pokračovať runs the annotations save flow, then closes", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Uložiť a pokračovať" }));

    await waitFor(() => expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledTimes(1));
    expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledWith(
      expect.objectContaining({ input: DOC_A, output: work("annotations") }),
    );
    expect(commandFakes.saveDocument).toHaveBeenCalledWith(work("annotations"), OUTPUT_PATH, null);
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(0);
    expect(tauriWindow.close).toHaveBeenCalledTimes(1);
  });

  // Oracle: plan 177 A3 fix note, F2. The exit deletes only a base copy that
  // no record names, so the record must be gone before the window closes.
  it("Uložiť a pokračovať waits until the autosave row is gone, then closes", async () => {
    let rowGone!: () => void;
    commandFakes.autosaveDelete.mockImplementation(
      () => new Promise((done) => (rowGone = () => done({ status: "ok", data: null }))),
    );
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    useAnnotations.getState().add(DOC_A, NOTE);
    render(<CloseGuardDialog />);
    await triggerClose();

    await userEvent.setup().click(await screen.findByRole("button", { name: "Uložiť a pokračovať" }));
    await waitFor(() => expect(commandFakes.autosaveDelete).toHaveBeenCalled());
    await act(() => new Promise<void>((done) => setTimeout(done, 20)));
    expect(tauriWindow.close).not.toHaveBeenCalled();

    commandFakes.autosaveDelete.mockResolvedValue({ status: "ok", data: null });
    rowGone();
    await waitFor(() => expect(tauriWindow.close).toHaveBeenCalledOnce());
  });

  it("Uložiť a pokračovať stays open when the save dialog is cancelled", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(null);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Uložiť a pokračovať" }));

    await waitFor(() => expect(fakeBridge.pickSavePath).toHaveBeenCalled());
    expect(commandFakes.applyAnnotationsCmd).not.toHaveBeenCalled();
    expect(tauriWindow.close).not.toHaveBeenCalled();
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(1);
    expect(screen.getByText("Zavrieť PDF Editor?")).toBeInTheDocument();
  });

  it("the re-issued close is no longer vetoed after Pokračovať bez uloženia", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    expect(await triggerClose()).toHaveBeenCalledTimes(1);

    await user.click(await screen.findByRole("button", { name: "Pokračovať bez uloženia" }));
    await waitFor(() => expect(tauriWindow.close).toHaveBeenCalledTimes(1));

    expect(await triggerClose()).not.toHaveBeenCalled();
  });

  it("Uložiť a pokračovať keeps the dialog open when only a text draft is unsaved", async () => {
    useDocuments.getState().markDirty(DOC_A, true);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Uložiť a pokračovať" }));

    expect(
      await screen.findByText("Najskôr použite úpravu textu alebo zmeny strán. Potom uložte."),
    ).toBeInTheDocument();
    expect(fakeBridge.pickSavePath).not.toHaveBeenCalled();
    expect(commandFakes.applyAnnotationsCmd).not.toHaveBeenCalled();
    expect(tauriWindow.close).not.toHaveBeenCalled();
    expect(useDocuments.getState().documents.get(DOC_A)?.dirty).toBe(true);
    expect(screen.getByText("Zavrieť PDF Editor?")).toBeInTheDocument();
  });

  it("Uložiť a pokračovať saves pending annotations but keeps the dialog open when a text draft remains", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    useDocuments.getState().markDirty(DOC_A, true);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Uložiť a pokračovať" }));

    await waitFor(() => expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledTimes(1));
    expect(
      await screen.findByText("Najskôr použite úpravu textu alebo zmeny strán. Potom uložte."),
    ).toBeInTheDocument();
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(0);
    expect(useDocuments.getState().documents.get(DOC_A)?.dirty).toBe(true);
    expect(tauriWindow.close).not.toHaveBeenCalled();
    expect(screen.getByText("Zavrieť PDF Editor?")).toBeInTheDocument();
  });

  it("Pokračovať bez uloženia clears a text-draft-only document and closes", async () => {
    useDocuments.getState().markDirty(DOC_A, true);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Pokračovať bez uloženia" }));

    expect(useDocuments.getState().documents.get(DOC_A)?.dirty).toBe(false);
    await waitFor(() => expect(tauriWindow.close).toHaveBeenCalledTimes(1));
  });

  // Plan 177 A6: page changes of Organize are written only by "Apply changes".
  it("asks for staged pages, keeps them at Save and drops them at Continue without saving", async () => {
    useOrganizeStore.getState().setOrg(DOC_A, 3, reverse(createOrganizeState(3)));
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Uložiť a pokračovať" }));
    expect(
      await screen.findByText("Najskôr použite úpravu textu alebo zmeny strán. Potom uložte."),
    ).toBeVisible();
    expect(tauriWindow.close).not.toHaveBeenCalled();
    expect(useOrganizeStore.getState().byDoc[DOC_A]).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Pokračovať bez uloženia" }));
    await waitFor(() => expect(tauriWindow.close).toHaveBeenCalledTimes(1));
    expect(useOrganizeStore.getState().byDoc[DOC_A]).toBeUndefined();
  });

  // Plan 119 p1c: a typed AcroForm value is unsaved work. The close guard
  // asks, saves it on Uložiť and drops it on Neukladať.
  it("asks before closing when only an AcroForm value is typed", async () => {
    useFormDrafts.getState().setValue(DOC_A, "10:0", "Bob", PLACE);
    render(<CloseGuardDialog />);

    const preventDefault = await triggerClose();

    expect(preventDefault).toHaveBeenCalledTimes(1);
    expect(tauriWindow.close).not.toHaveBeenCalled();
    expect(await screen.findByText("Zavrieť PDF Editor?")).toBeInTheDocument();
  });

  it("Uložiť a pokračovať writes the typed AcroForm value, then closes", async () => {
    useFormDrafts.getState().setValue(DOC_A, "10:0", "Bob", PLACE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Uložiť a pokračovať" }));

    await waitFor(() => expect(commandFakes.setFormValuesCmd).toHaveBeenCalledTimes(1));
    expect(commandFakes.setFormValuesCmd).toHaveBeenCalledWith(
      expect.objectContaining({
        input: DOC_A,
        output: work("form"),
        updates: [{ field_id: "10:0", value: "Bob" }],
      }),
    );
    expect(commandFakes.saveDocument).toHaveBeenCalledWith(work("form"), OUTPUT_PATH, null);
    expect(hasDirtyFormDraft(DOC_A)).toBe(false);
    await waitFor(() => expect(tauriWindow.close).toHaveBeenCalledTimes(1));
  });

  it("Pokračovať bez uloženia drops the typed AcroForm value and closes", async () => {
    useFormDrafts.getState().setValue(DOC_A, "10:0", "Bob", PLACE);
    const user = userEvent.setup();
    render(<CloseGuardDialog />);
    await triggerClose();

    await user.click(await screen.findByRole("button", { name: "Pokračovať bez uloženia" }));

    expect(commandFakes.setFormValuesCmd).not.toHaveBeenCalled();
    expect(hasDirtyFormDraft(DOC_A)).toBe(false);
    expect(useFormDrafts.getState().byDoc[DOC_A]).toBeUndefined();
    await waitFor(() => expect(tauriWindow.close).toHaveBeenCalledTimes(1));
  });

  it("lists every dirty document when several are open", async () => {
    useDocuments.getState().add({ id: DOC_B, path: DOC_B, pageCount: 1, dirty: false });
    useAnnotations.getState().add(DOC_A, NOTE);
    useAnnotations.getState().add(DOC_B, NOTE);
    render(<CloseGuardDialog />);
    await triggerClose();

    // Plan 177 A1: one line for each document.
    expect(await screen.findAllByRole("listitem")).toHaveLength(2);
    expect(screen.getAllByRole("listitem").map((item) => item.textContent)).toEqual([
      "a.pdf",
      "b.pdf",
    ]);
  });
});

/** Asks the guard to close the tab of DOC_A, as `DocumentTabs` does, and
 * runs `onClosed` when the answer is "proceed". */
function askToCloseTab(onClosed: () => void) {
  void useCloseGuard
    .getState()
    .request("tab", [DOC_A])
    .then((answer) => {
      if (answer === "proceed") onClosed();
    });
}

describe("CloseGuardDialog - tab scope", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("sk");
    vi.clearAllMocks();
    resetFakeBridge();
    tauriWindow.handler = null;
    tauriWindow.close.mockClear();
    commandFakes.applyAnnotationsCmd.mockResolvedValue({ status: "ok", data: [] });
    commandFakes.autosaveDelete.mockResolvedValue({ status: "ok", data: null });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useCloseGuard.setState({ pending: null });
    useFilledFields.setState({ byDoc: {} });
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: false });
  });

  it("Pokračovať bez uloženia runs the tab close instead of destroying the window", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    const onClosed = vi.fn();
    render(<CloseGuardDialog />);
    askToCloseTab(onClosed);

    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Pokračovať bez uloženia" }));

    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(commandFakes.autosaveDelete).toHaveBeenCalledWith(DOC_A);
    expect(tauriWindow.close).not.toHaveBeenCalled();
  });

  it("Uložiť a pokračovať runs the same save flow, then runs the tab close", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    fakeBridge.pickSavePath.mockResolvedValue(OUTPUT_PATH);
    const onClosed = vi.fn();
    render(<CloseGuardDialog />);
    askToCloseTab(onClosed);

    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Uložiť a pokračovať" }));

    await waitFor(() => expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledTimes(1));
    expect(commandFakes.applyAnnotationsCmd).toHaveBeenCalledWith(
      expect.objectContaining({ input: DOC_A, output: work("annotations") }),
    );
    expect(commandFakes.saveDocument).toHaveBeenCalledWith(work("annotations"), OUTPUT_PATH, null);
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(0);
    expect(onClosed).toHaveBeenCalledTimes(1);
    expect(tauriWindow.close).not.toHaveBeenCalled();
  });

  it("Zrušiť does not run the tab close", async () => {
    useAnnotations.getState().add(DOC_A, NOTE);
    const onClosed = vi.fn();
    render(<CloseGuardDialog />);
    askToCloseTab(onClosed);

    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Zrušiť" }));

    expect(onClosed).not.toHaveBeenCalled();
    expect(useAnnotations.getState().byDoc[DOC_A]).toHaveLength(1);
  });
});

// Plan 177 A1, task 4 (spec 6.8 "Close and update", R14): the dialog says
// why it opened and lists the unsaved documents, one per line.
describe("CloseGuardDialog - reasons and the update guard", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    vi.clearAllMocks();
    resetFakeBridge();
    commandFakes.autosaveDelete.mockResolvedValue({ status: "ok", data: null });
    commandFakes.downloadUpdate.mockResolvedValue({ status: "ready", version: "1.2.0", detail: null });
    useAnnotations.setState({ byDoc: {}, mode: "highlight" });
    useFormDrafts.setState({ byDoc: {} });
    useFilledFields.setState({ byDoc: {} });
    useCloseGuard.setState({ pending: null });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC_A, path: DOC_A, pageCount: 1, dirty: true });
    useDocuments.getState().add({ id: DOC_B, path: DOC_B, pageCount: 1, dirty: true });
    useUpdateStore.setState({
      result: {
        status: "available",
        current_version: "1.1.0",
        latest_version: "1.2.0",
        tag: "v1.2.0",
        release_url: null,
        detail: null,
      },
      installPhase: "idle",
      installResult: null,
    });
  });

  it("close_dialog_names_reason_and_lists_documents", async () => {
    const titles = [
      ["tab", "Close this document?"],
      ["window", "Close PDF Editor?"],
      ["update", "Install the update?"],
    ] as const;
    for (const [reason, title] of titles) {
      const { unmount } = render(<CloseGuardDialog />);
      void useCloseGuard.getState().request(reason, [DOC_A, DOC_B]);

      expect(await screen.findByRole("heading", { name: title })).toBeInTheDocument();
      expect(screen.getByText("These documents have unsaved changes:")).toBeInTheDocument();
      expect(screen.getAllByRole("listitem").map((item) => item.textContent)).toEqual([
        "a.pdf",
        "b.pdf",
      ]);
      expect(screen.getByRole("button", { name: "Save and continue" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Continue without saving" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
      act(() => useCloseGuard.getState().dismiss());
      unmount();
    }
  });

  // Review focus 5.
  it("update_close_dialog_cancel_keeps_documents", async () => {
    render(<CloseGuardDialog />);
    let ready: Promise<boolean> | undefined;
    act(() => {
      ready = useUpdateStore.getState().downloadUpdate();
    });

    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Cancel" }));

    await expect(ready).resolves.toBe(false);
    expect(commandFakes.downloadUpdate).not.toHaveBeenCalled();
    expect(useDocuments.getState().documents.get(DOC_A)?.dirty).toBe(true);
    expect(useDocuments.getState().documents.get(DOC_B)?.dirty).toBe(true);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("continue without saving discards the work, then starts the download", async () => {
    render(<CloseGuardDialog />);
    let ready: Promise<boolean> | undefined;
    act(() => {
      ready = useUpdateStore.getState().downloadUpdate();
    });

    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Continue without saving" }));

    await expect(ready).resolves.toBe(true);
    expect(commandFakes.downloadUpdate).toHaveBeenCalledWith("v1.2.0");
    expect(useDocuments.getState().documents.get(DOC_A)?.dirty).toBe(false);
    expect(useDocuments.getState().documents.get(DOC_B)?.dirty).toBe(false);
  });
});
