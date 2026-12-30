// Plan 177 A5, part F: the "Save to send" dialog. Oracle: controller calls
// 13, 31 and 32 and the brief of part F (the list names each kind in words,
// the notes with their text, the hidden layer; a signed file asks first; a
// lost letter names its field).
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { FlatCopyArgs, FlatCopyStage, FlattenReport } from "@/bindings";
import i18n from "@/i18n";
import { OpenFilesContext, unavailableOpening } from "@/components/opening/openFilesContext";
import { useDocuments } from "@/stores/documentStore";
import { certificate } from "@/test/certificates";

const channels = vi.hoisted(() => [] as { onmessage?: (stage: FlatCopyStage) => void }[]);
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage?: (stage: FlatCopyStage) => void;
    constructor() {
      channels.push(this);
    }
  },
}));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
const commandFakes = vi.hoisted(() => ({
  makeFlatCopyCmd: vi.fn(),
  saveFlatCopyCmd: vi.fn(),
  listCertificatesCmd: vi.fn(),
  signCopyCmd: vi.fn(),
  signedFileIsKept: vi.fn(),
  cancelJob: vi.fn(),
  workFilePath: vi.fn(),
  deleteWorkFiles: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@/lib/documentSave", async () => ({
  writePendingAnnotationsCopy: vi.fn(async () => ({ ok: true, value: [] })),
  inSaveFolder: (_docId: string, path: string) => path,
}));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { SendDialog } from "../SendDialog";

const DOC = "A:\\docs\\contract.pdf";
const COPY = "C:\\work\\flat-copy-1.pdf";

const EMPTY: FlattenReport = {
  items: [],
  form_fields: 0,
  links: 0,
  layers: 0,
  hidden_layers: 0,
  notes: [],
  notes_left_out: 0,
  hidden_items: 0,
  empty_items: 0,
  prints_now: 0,
  signatures: 0,
  empty_signature_fields: 0,
  attached_files: 0,
  cut_fields: [],
};

const ok = <T,>(data: T) => ({ status: "ok" as const, data });
const failed = (key: string, data: object = {}) => ({ status: "error", error: { key, data } });

function makesCopy(report: Partial<FlattenReport>) {
  commandFakes.makeFlatCopyCmd.mockResolvedValue(ok({ path: COPY, report: { ...EMPTY, ...report } }));
}

function openDialog() {
  const onOpenChange = vi.fn();
  const { unmount } = render(<SendDialog open docId={DOC} onOpenChange={onOpenChange} />);
  return { onOpenChange, unmount };
}

const list = () => screen.findByRole("region", { name: "What is in the copy" });
const save = () => screen.getByRole("button", { name: "Save copy…" });
const linesUnder = async (title: string) => {
  const heading = within(await list()).getByRole("heading", { name: title });
  const items = within(heading.parentElement!).getAllByRole("listitem");
  return items.map((item) => item.textContent);
};

describe("SendDialog", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    vi.clearAllMocks();
    channels.length = 0;
    resetFakeBridge();
    commandFakes.workFilePath.mockResolvedValue(ok("C:\\work\\send-1.pdf"));
    commandFakes.deleteWorkFiles.mockResolvedValue(ok(null));
    commandFakes.cancelJob.mockResolvedValue(ok(null));
    commandFakes.signedFileIsKept.mockResolvedValue(ok(false));
    commandFakes.saveFlatCopyCmd.mockResolvedValue(ok(null));
    commandFakes.signCopyCmd.mockResolvedValue(ok(null));
    commandFakes.listCertificatesCmd.mockResolvedValue(ok([certificate("Anna Example")]));
    makesCopy({});
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
  });

  it("names what is part of the page in words, with the counts of the copy", async () => {
    makesCopy({
      items: [
        { kind: "highlight", count: 3 },
        { kind: "stamp", count: 1 },
        { kind: "other", count: 2 },
      ],
      form_fields: 12,
    });
    openDialog();
    expect(await linesUnder("Now part of the page")).toEqual([
      "3 highlights",
      "1 stamp, picture or signature",
      "2 other items",
      "12 form fields",
    ]);
  });

  it("names the text of each note that is lost, and what else is not in the copy", async () => {
    makesCopy({
      items: [{ kind: "note", count: 1 }],
      notes: [{ page: 2, text: "Call the client" }],
      hidden_items: 2,
      empty_signature_fields: 1,
      attached_files: 1,
      empty_items: 1,
    });
    openDialog();
    expect(await linesUnder("Not in the copy")).toEqual([
      "The text of 1 commentPage 2: Call the client",
      "Page 2: Call the client",
      "2 items that the document hides",
      "1 file that was attached to a page",
      "1 empty signature field",
      "1 item with nothing to see",
    ]);
  });

  it("warns first about what a recipient can find and what looks different", async () => {
    makesCopy({
      items: [{ kind: "redaction_mark", count: 1 }],
      layers: 2,
      hidden_layers: 1,
      links: 4,
      prints_now: 1,
      cut_fields: ["Street"],
    });
    openDialog();
    expect(await linesUnder("Check before you send")).toEqual([
      "1 field is too small for its text, so a part of the text cannot be seen:Street",
      "Street",
      "1 hidden layer is still in the copy, and the person who gets it can show it.",
      "1 redaction mark covers nothing. The text under it is still in the copy.",
      "1 item did not print before. It prints now.",
    ]);
    expect(await linesUnder("Unchanged in the copy")).toEqual(["4 links", "2 layers"]);
  });

  it("puts what is lost before what is in the page, so that a long list hides no loss", async () => {
    makesCopy({
      items: [{ kind: "stamp", count: 1 }],
      notes: [{ page: 1, text: "Call Eva" }],
      hidden_layers: 1,
      layers: 1,
    });
    openDialog();
    const headings = within(await list()).getAllByRole("heading");
    expect(headings.map((heading) => heading.textContent)).toEqual([
      "Check before you send",
      "Not in the copy",
      "Now part of the page",
      "Unchanged in the copy",
    ]);
  });

  it("says so when nothing had to go into the pages", async () => {
    openDialog();
    expect(await list()).toHaveTextContent("Nothing had to go into the pages");
    expect(save()).toBeEnabled();
  });

  it("uses the Slovak plural forms", async () => {
    await i18n.changeLanguage("sk");
    makesCopy({
      items: [
        { kind: "highlight", count: 3 },
        { kind: "line", count: 5 },
      ],
      form_fields: 1,
    });
    openDialog();
    const region = await screen.findByRole("region", { name: "Čo je v kópii" });
    const items = within(region).getAllByRole("listitem").map((item) => item.textContent);
    expect(items).toEqual(["3 zvýraznenia", "5 čiar", "1 pole formulára"]);
  });

  it("shows the step of the run, and nothing can be saved before its end", async () => {
    commandFakes.makeFlatCopyCmd.mockReturnValue(new Promise(() => {}));
    openDialog();
    await waitFor(() => expect(channels).toHaveLength(1));
    channels[0]!.onmessage?.("drawing");
    expect(await screen.findByText("Drawing into the pages…")).toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Making the copy" })).toHaveAttribute(
      "aria-valuenow",
      "1",
    );
    expect(save()).toBeDisabled();
  });

  it("puts the copy at the chosen name and shows it in the folder", async () => {
    const target = "A:\\docs\\for Ján.pdf";
    fakeBridge.pickSavePath.mockResolvedValue(target);
    openDialog();
    await list();
    await userEvent.click(save());
    expect(await screen.findByText("The copy is saved: for Ján.pdf")).toBeInTheDocument();
    expect(commandFakes.saveFlatCopyCmd).toHaveBeenCalledWith(COPY, target, [DOC]);
    await userEvent.click(screen.getByRole("button", { name: "Show in folder" }));
    expect(fakeBridge.revealSavedFile).toHaveBeenCalledWith(target);
  });

  it("says that the copy is gone when Show in folder does not find it", async () => {
    const target = "A:\\docs\\copy.pdf";
    fakeBridge.pickSavePath.mockResolvedValue(target);
    fakeBridge.revealSavedFile.mockRejectedValue(new Error("not found"));
    const sayNotFound = vi.fn();
    render(
      <OpenFilesContext.Provider value={{ ...unavailableOpening, sayNotFound }}>
        <SendDialog open docId={DOC} onOpenChange={() => {}} />
      </OpenFilesContext.Provider>,
    );
    await list();
    await userEvent.click(save());
    await userEvent.click(await screen.findByRole("button", { name: "Show in folder" }));
    await waitFor(() => expect(sayNotFound).toHaveBeenCalledWith(target));
  });

  it("names the field and the letters when a letter would be lost", async () => {
    commandFakes.makeFlatCopyCmd.mockResolvedValue(
      failed("flat_text_lost", { field: "Meno", page: 2, letters: "ж" }),
    );
    openDialog();
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("The form field “Meno” on page 2 has letters");
    expect(alert).toHaveTextContent("(ж)");
    expect(alert).toHaveTextContent("No copy was made. Your document is unchanged.");
    expect(save()).toBeDisabled();
  });

  it("says that the chosen file is open, and keeps the copy for another name", async () => {
    fakeBridge.pickSavePath.mockResolvedValue(DOC);
    commandFakes.saveFlatCopyCmd.mockResolvedValue(failed("flat_target_open"));
    openDialog();
    await list();
    await userEvent.click(save());
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "This file is open in PDF Editor. Choose another name for the copy.",
    );
    expect(save()).toBeEnabled();
  });

  it("leaves the notes out when the user wants it, and can put them back", async () => {
    commandFakes.makeFlatCopyCmd.mockImplementation(async ({ without_notes }: FlatCopyArgs) =>
      ok({
        path: COPY,
        report: without_notes
          ? { ...EMPTY, notes_left_out: 2 }
          : { ...EMPTY, items: [{ kind: "note", count: 2 }] },
      }),
    );
    openDialog();
    expect(await linesUnder("Now part of the page")).toEqual(["2 note icons"]);

    await userEvent.click(screen.getByRole("checkbox", { name: "Leave the notes out of the copy" }));
    expect(await linesUnder("Not in the copy")).toEqual(["2 notes, with their text"]);

    await userEvent.click(screen.getByRole("checkbox", { name: "Leave the notes out of the copy" }));
    expect(await linesUnder("Now part of the page")).toEqual(["2 note icons"]);
  });

  it("does not offer to leave notes out of a document with none", async () => {
    openDialog();
    await list();
    expect(screen.queryByRole("checkbox", { name: /notes/ })).toBeNull();
  });

  // The UI side of `save_to_send_refused_by_default_on_signed_pdf`.
  it("makes no copy of a signed file before the user confirms", async () => {
    commandFakes.makeFlatCopyCmd.mockImplementation(async ({ signature_may_go }: FlatCopyArgs) =>
      signature_may_go
        ? ok({ path: COPY, report: { ...EMPTY, signatures: 1 } })
        : failed("flat_signed"),
    );
    openDialog();
    const confirm = await screen.findByRole("checkbox", { name: "Make a copy with no signature" });
    expect(confirm).not.toBeChecked();
    expect(screen.getByText(/The copy has other content, so it has no signature/)).toBeVisible();
    expect(save()).toBeDisabled();
    expect(screen.queryByRole("alert")).toBeNull();

    await userEvent.click(confirm);
    expect(await linesUnder("Not in the copy")).toEqual(["1 digital signature"]);
    expect(save()).toBeEnabled();

    await userEvent.click(confirm);
    await waitFor(() => expect(save()).toBeDisabled());
  });

  it("cancels the run and deletes its files when the dialog closes", async () => {
    let finish = (_: unknown) => {};
    commandFakes.makeFlatCopyCmd.mockReturnValue(new Promise((done) => (finish = done)));
    const { unmount } = openDialog();
    await waitFor(() => expect(commandFakes.makeFlatCopyCmd).toHaveBeenCalled());
    unmount();
    finish(ok({ path: COPY, report: EMPTY }));
    await waitFor(() =>
      expect(commandFakes.deleteWorkFiles).toHaveBeenCalledWith(["C:\\work\\send-1.pdf", COPY]),
    );
    const { job_id } = commandFakes.makeFlatCopyCmd.mock.calls[0]![0] as FlatCopyArgs;
    expect(commandFakes.cancelJob).toHaveBeenCalledWith(job_id);
  });

  it("closes with Escape and with Cancel", async () => {
    const { onOpenChange } = openDialog();
    await list();
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onOpenChange.mock.calls).toEqual([[false], [false]]);
  });

  // ---- the option to sign (part C) ----

  const signs = () => screen.getByRole("checkbox", { name: "Sign the copy with a certificate" });

  it("reads no certificate and signs nothing while the option is off", async () => {
    fakeBridge.pickSavePath.mockResolvedValue("A:\\docs\\to send.pdf");
    openDialog();
    await list();
    expect(signs()).not.toBeChecked();
    await userEvent.click(save());
    expect(await screen.findByText("The copy is saved: to send.pdf")).toBeVisible();
    expect(commandFakes.listCertificatesCmd).not.toHaveBeenCalled();
    expect(commandFakes.signCopyCmd).not.toHaveBeenCalled();
  });

  it("signs the finished copy with the certificate of the list", async () => {
    fakeBridge.pickSavePath.mockResolvedValue("A:\\docs\\to send.pdf");
    openDialog();
    await list();
    await userEvent.click(signs());
    expect(await screen.findByRole("radio", { name: /Anna Example/ })).toBeChecked();
    await userEvent.click(save());
    expect(await screen.findByText("The copy is saved: to send.pdf")).toBeVisible();
    expect(commandFakes.signCopyCmd.mock.calls[0]![0]).toMatchObject({
      input: COPY,
      certificate: certificate("Anna Example").hash,
      target: "A:\\docs\\to send.pdf",
    });
    expect(commandFakes.saveFlatCopyCmd).not.toHaveBeenCalled();
  });

  it("saves nothing until a certificate is chosen", async () => {
    commandFakes.listCertificatesCmd.mockResolvedValue(ok([]));
    openDialog();
    await list();
    expect(save()).toBeEnabled();
    await userEvent.click(signs());
    expect(await screen.findByText(/Windows has no certificate that can sign/)).toBeVisible();
    expect(save()).toBeDisabled();
    await userEvent.click(signs());
    expect(save()).toBeEnabled();
  });

  it("waits for Windows with no way to change the copy", async () => {
    fakeBridge.pickSavePath.mockResolvedValue("A:\\docs\\to send.pdf");
    commandFakes.signCopyCmd.mockReturnValue(new Promise(() => {}));
    makesCopy({ items: [{ kind: "note", count: 1 }] });
    openDialog();
    await list();
    await userEvent.click(signs());
    await screen.findByRole("radio", { name: /Anna Example/ });
    await userEvent.click(save());
    expect(await screen.findByText(/If Windows or your card asks for a PIN/)).toBeVisible();
    expect(signs()).toBeDisabled();
    expect(screen.getByRole("checkbox", { name: /notes/ })).toBeDisabled();
    expect(save()).toBeDisabled();
  });

  it("says why the copy has no signature, and saves no copy without one", async () => {
    fakeBridge.pickSavePath.mockResolvedValue("A:\\docs\\to send.pdf");
    commandFakes.signCopyCmd.mockResolvedValue(failed("sign_key_away"));
    openDialog();
    await list();
    await userEvent.click(signs());
    await screen.findByRole("radio", { name: /Anna Example/ });
    await userEvent.click(save());
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("The key of this certificate is not there.");
    expect(alert).toHaveTextContent("The copy is not saved yet.");
    // Plan 177 A6, call 21: the error goes into the part that scrolls, and the
    // buttons are outside of it, so a small window does not push them out.
    const scrolled = alert.closest(".overflow-y-auto")!;
    expect(scrolled).not.toContainElement(save());
    expect(scrolled).not.toContainElement(screen.getByRole("button", { name: "Cancel" }));
    expect(commandFakes.saveFlatCopyCmd).not.toHaveBeenCalled();
  });
});
