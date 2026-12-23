// Plan 177 A3 P4: the recovery dialog after a timed save (mechanism M11).
// `timedSave.disk.test.tsx` holds the restore of a full crash; here are the
// cases where a restore is not safe and the choices of the user.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { historyStore } from "@/stores/historyStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { FakeDisk } from "@/test/saveDisk";
import { saveDocument } from "@/lib/documentSave";
import { putRecoveryRecord } from "@/lib/recoveryRecord";
import { timedSaveNow } from "@/lib/timedSave";
import { hasUnsavedWork } from "@/lib/unsavedWork";
import { DocumentAutosave } from "../DocumentAutosave";

const SAVED = "A:\\docs\\saved.pdf";
const NOTE = { type: "note", page: 0, x: 0, y: 0, icon: "comment", color: [0, 0, 0] } as const;

let disk: FakeDisk;
let doc: string;

const draw = (contents: string) =>
  useAnnotations.getState().add(doc, { ...NOTE, contents } as Annotation);
const open = () =>
  useDocuments.getState().add({ id: doc, path: doc, pageCount: 1, dirty: false });

function forgetAll(): void {
  cleanup();
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  useAnnotations.setState({ byDoc: {} });
  historyStore.setState({ byDoc: {} });
}

/** A manual save, a timed save, one more item, then the app stops. */
async function crashAfterTimedSave(): Promise<void> {
  draw("before");
  fakeBridge.pickSavePath.mockResolvedValue(SAVED);
  await saveDocument(doc);
  draw("timed");
  await timedSaveNow(doc);
  draw("later");
  await putRecoveryRecord(doc);
  forgetAll();
  open();
}

const restoreButton = () => screen.findByRole("button", { name: "Restore" });

describe("recovery after a timed save", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    resetFakeBridge();
    forgetAll();
    disk = new FakeDisk();
    Object.assign(commandFakes, disk.commands);
    doc = await disk.addPdf("contract.pdf");
    open();
  });

  it("the restored work is unsaved, and Save writes over the saved file", async () => {
    await crashAfterTimedSave();
    render(<DocumentAutosave path={doc} />);
    await userEvent.click(await restoreButton());
    expect(hasUnsavedWork(doc)).toBe(true);
    fakeBridge.pickSavePath.mockClear();
    await saveDocument(doc);

    expect(await disk.contents(SAVED)).toEqual(["before", "timed", "later"]);
    expect(fakeBridge.pickSavePath).not.toHaveBeenCalled();
  });

  it("when the saved file changed, the work goes onto the base copy and Save asks for a path", async () => {
    await crashAfterTimedSave();
    await disk.changeOutside(SAVED);
    render(<DocumentAutosave path={doc} />);
    await userEvent.click(await restoreButton());
    const other = "A:\\docs\\other.pdf";
    fakeBridge.pickSavePath.mockResolvedValue(other);
    await saveDocument(doc);

    expect(await disk.contents(other)).toEqual(["before", "timed", "later"]);
    expect(await disk.contents(SAVED)).toEqual(["before", "timed"]);
  });

  it("when the base copy is gone, it says why and offers no restore", async () => {
    await crashAfterTimedSave();
    for (const path of disk.baseCopies()) await disk.remove(path);
    render(<DocumentAutosave path={doc} />);

    expect(
      await screen.findByText(
        "The app cannot restore this work. The file that it belongs to was changed or is missing.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Restore" })).not.toBeInTheDocument();
    await userEvent.click(screen.getAllByRole("button", { name: "Close" })[0]);
    expect(useAnnotations.getState().byDoc[doc]).toBeUndefined();
    expect(disk.records.size).toBe(1);
  });

  it("Discard deletes the record and the base copy that it names", async () => {
    await crashAfterTimedSave();
    expect(disk.baseCopies()).toHaveLength(1);
    render(<DocumentAutosave path={doc} />);
    await userEvent.click(await screen.findByRole("button", { name: "Discard" }));

    await waitFor(() => expect(disk.baseCopies()).toEqual([]));
    expect(disk.records.size).toBe(0);
  });

  // A record that names a base copy is safe also when the opened file is
  // newer: the timed save wrote that file.
  it("is offered when the timed save wrote the opened file after the record", async () => {
    await crashAfterTimedSave();
    fakeBridge.fileMtimeMs.mockResolvedValue(Date.now() + 60_000);
    render(<DocumentAutosave path={doc} />);

    expect(await restoreButton()).toBeInTheDocument();
  });

  it("is not offered for the work of this session when the tab is shown again", async () => {
    draw("mine");
    await putRecoveryRecord(doc);
    disk.commands.autosaveGet.mockClear();
    render(<DocumentAutosave path={doc} />);
    await Promise.resolve();

    expect(disk.commands.autosaveGet).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
