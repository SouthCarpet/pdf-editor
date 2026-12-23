// Plan 177 A3 P4: the close question after a timed save. The file already
// holds the last timed save, and "Continue without saving" leaves it there,
// so the question names its time. Oracle: the P4 section of the plan and
// mechanism M10.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import type { Annotation } from "@/bindings";
import { useAnnotations } from "@/stores/annotationsStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { useDocuments } from "@/stores/documentStore";
import { historyStore } from "@/stores/historyStore";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/tauri/windowClose", () => ({
  onWindowCloseRequested: async () => () => {},
  requestWindowClose: async () => {},
}));
const commandFakes = vi.hoisted(() => ({}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { FakeDisk } from "@/test/saveDisk";
import { saveDocument } from "@/lib/documentSave";
import { startBaseCopyCleanup } from "@/lib/fileAutosave";
import { putRecoveryRecord } from "@/lib/recoveryRecord";
import { timedSaveNow } from "@/lib/timedSave";
import { CloseGuardDialog } from "../CloseGuardDialog";

const SAVED = "A:\\docs\\saved.pdf";
const NOTE = { type: "note", page: 0, x: 0, y: 0, icon: "comment", color: [0, 0, 0] } as const;

let disk: FakeDisk;
let doc: string;

const draw = (contents: string) =>
  useAnnotations.getState().add(doc, { ...NOTE, contents } as Annotation);

/** The user saved once, a timed save ran at 14:05, then came one change. */
async function changedAfterTimedSave(): Promise<void> {
  draw("before");
  fakeBridge.pickSavePath.mockResolvedValue(SAVED);
  await saveDocument(doc);
  draw("timed");
  vi.spyOn(Date, "now").mockReturnValue(new Date(2026, 11, 23, 14, 5).getTime());
  expect(await timedSaveNow(doc)).toEqual({ outcome: "saved" });
  vi.mocked(Date.now).mockRestore();
  draw("later");
}

describe("the close question after a timed save", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    resetFakeBridge();
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useAnnotations.setState({ byDoc: {} });
    historyStore.setState({ byDoc: {} });
    useCloseGuard.setState({ pending: null });
    disk = new FakeDisk();
    Object.assign(commandFakes, disk.commands);
    doc = await disk.addPdf("contract.pdf");
    useDocuments.getState().add({ id: doc, path: doc, pageCount: 1, dirty: false });
  });

  it.each([
    ["en-GB", "The file keeps the automatic save from 23 Dec 2026, 14:05."],
    ["en-US", "The file keeps the automatic save from Dec 23, 2026, 2:05 PM."],
    ["sk", "V súbore zostane automatické uloženie z 23. 12. 2026, 14:05."],
  ])("names the time of the last timed save in %s", async (language, text) => {
    await changedAfterTimedSave();
    await i18n.changeLanguage(language);
    void useCloseGuard.getState().request("tab", [doc]);
    render(<CloseGuardDialog />);

    const line = within(screen.getByRole("listitem")).getByText(/2026/);
    expect(line.textContent?.replace(/[\u00a0\u202f]/g, " ")).toBe(text);
  });

  it("says nothing about a timed save when there was none", () => {
    draw("first");
    void useCloseGuard.getState().request("tab", [doc]);
    render(<CloseGuardDialog />);

    expect(screen.getByRole("listitem")).toHaveTextContent(/^contract\.pdf$/);
  });

  it("Continue without saving leaves the last timed save, and forgets the rest", async () => {
    const stop = startBaseCopyCleanup();
    await changedAfterTimedSave();
    await putRecoveryRecord(doc);
    const answer = useCloseGuard.getState().request("tab", [doc]);
    render(<CloseGuardDialog />);
    await userEvent.click(screen.getByRole("button", { name: "Continue without saving" }));

    expect(await answer).toBe("proceed");
    expect(await disk.contents(SAVED)).toEqual(["before", "timed"]);
    await waitFor(() => expect(disk.baseCopies()).toEqual([]));
    expect(disk.records.size).toBe(0);
    stop();
  });

  it("Save and continue writes each item once", async () => {
    await changedAfterTimedSave();
    const answer = useCloseGuard.getState().request("tab", [doc]);
    render(<CloseGuardDialog />);
    await userEvent.click(screen.getByRole("button", { name: "Save and continue" }));

    expect(await answer).toBe("proceed");
    expect(await disk.contents(SAVED)).toEqual(["before", "timed", "later"]);
  });
});
