// Plan 177 A5, part C: the "Sign with certificate" dialog. Oracle: controller
// calls 33 to 40 and the brief of part C (each certificate that cannot sign has
// its reason, a date that is over needs a yes, pending items on a signed file
// need a yes, a cancel is no error, no text says "valid" or "trusted").
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { CertificateInfo, SignCopyArgs, SignatureState } from "@/bindings";
import i18n from "@/i18n";
import { OpenFilesContext, unavailableOpening } from "@/components/opening/openFilesContext";
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";
import { certificate } from "@/test/certificates";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
const commandFakes = vi.hoisted(() => ({
  listCertificatesCmd: vi.fn(),
  signCopyCmd: vi.fn(),
  signatureState: vi.fn(),
  signedFileIsKept: vi.fn(),
  cancelJob: vi.fn(),
  workFilePath: vi.fn(),
  deleteWorkFiles: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@/lib/documentSave", () => ({
  writePendingAnnotationsCopy: vi.fn(async () => ({ ok: true, value: [] })),
  inSaveFolder: (_docId: string, path: string) => path,
}));

import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { SignDialog } from "../SignDialog";

const DOC = "A:\\docs\\contract.pdf";
const TARGET = "A:\\docs\\contract.signed.pdf";
const ANNA = certificate("Anna Example");
const BORIS = certificate("Boris Example");
const OVER = certificate("Old Example", { date: "over", ends_at_ms: Date.UTC(2024, 2, 31, 12) });

const ok = <T,>(data: T) => ({ status: "ok" as const, data });
const failed = (key: string, data: object = {}) => ({ status: "error", error: { key, data } });

function windowsHas(...certificates: CertificateInfo[]) {
  commandFakes.listCertificatesCmd.mockResolvedValue(ok(certificates));
}

function documentIsSigned(state: SignatureState) {
  commandFakes.signatureState.mockResolvedValue(ok(state));
}

function addPendingItem() {
  useAnnotations.getState().add(DOC, {
    type: "note",
    page: 0,
    x: 90,
    y: 700,
    contents: "new",
    icon: "comment",
    color: [0, 0, 0],
  });
}

function openDialog() {
  const onOpenChange = vi.fn();
  const { unmount } = render(<SignDialog open docId={DOC} onOpenChange={onOpenChange} />);
  return { onOpenChange, unmount };
}

const row = (name: string) => screen.findByRole("radio", { name: new RegExp(name) });
const signButton = () => screen.getByRole("button", { name: "Sign…" });
const order = () => commandFakes.signCopyCmd.mock.calls[0]![0] as SignCopyArgs;

describe("SignDialog", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    vi.clearAllMocks();
    resetFakeBridge();
    fakeBridge.pickSavePath.mockResolvedValue(TARGET);
    commandFakes.signCopyCmd.mockResolvedValue(ok(null));
    commandFakes.signatureState.mockResolvedValue(ok(null));
    commandFakes.signedFileIsKept.mockResolvedValue(ok(false));
    commandFakes.cancelJob.mockResolvedValue(ok(null));
    commandFakes.workFilePath.mockResolvedValue(ok("C:\\work\\sign-1.pdf"));
    commandFakes.deleteWorkFiles.mockResolvedValue(ok(null));
    windowsHas(ANNA, BORIS);
    useAnnotations.setState({ byDoc: {} });
    useDocuments.setState({ documents: new Map(), activeDocId: null });
    useDocuments.getState().add({ id: DOC, path: DOC, pageCount: 1, dirty: false });
  });

  // ---- the list ----

  it("says the name, the issuer and the last day of a certificate", async () => {
    openDialog();
    const label = (await row("Anna Example")).closest("label")!;
    expect(label).toHaveTextContent("Anna Example");
    expect(label).toHaveTextContent("Issued by Test Office");
    expect(label).toHaveTextContent("Ends on 1 January 2028");
    expect(screen.getByText(/PDF Editor does not check who made it/)).toBeVisible();
  });

  it("says in plain words what is needed when Windows has no certificate", async () => {
    windowsHas();
    openDialog();
    expect(await screen.findByText(/Windows has no certificate that can sign/)).toBeVisible();
    expect(signButton()).toBeDisabled();
  });

  it("finds the certificate of a card that the user connects while the list is open", async () => {
    windowsHas();
    openDialog();
    const again = await screen.findByRole("button", { name: "Read the list again" });
    windowsHas(ANNA);
    await userEvent.click(again);
    expect(await row("Anna Example")).toBeChecked();
  });

  // The error of a card that is out says "read the list again".
  it("reads the list again also when it has a certificate, and keeps the choice", async () => {
    windowsHas(ANNA, certificate("Ben Example"));
    openDialog();
    await userEvent.click(await row("Ben Example"));
    windowsHas(ANNA, certificate("Ben Example"), certificate("Card Example"));
    await userEvent.click(screen.getByRole("button", { name: "Read the list again" }));
    expect(await row("Card Example")).not.toBeChecked();
    expect(await row("Ben Example")).toBeChecked();
  });

  it.each([
    ["key_kind", /this key is of another kind/],
    ["form", /not in the exact form that a signature needs/],
    ["key_usage", /its key is not for signatures/],
  ] as const)("shows the reason and no choice for %s", async (problem, reason) => {
    windowsHas(ANNA, certificate("Bad Example", { problem }));
    openDialog();
    const bad = await row("Bad Example");
    expect(bad).toBeDisabled();
    expect(bad).toHaveAccessibleName(reason);
  });

  it("chooses the only certificate that can sign", async () => {
    windowsHas(ANNA, certificate("Bad Example", { problem: "form" }));
    openDialog();
    expect(await row("Anna Example")).toBeChecked();
    expect(signButton()).toBeEnabled();
  });

  it("chooses none of two for the user", async () => {
    openDialog();
    expect(await row("Anna Example")).not.toBeChecked();
    expect(await row("Boris Example")).not.toBeChecked();
    expect(signButton()).toBeDisabled();
  });

  it("goes through the list with the arrow keys", async () => {
    openDialog();
    await userEvent.click(await row("Anna Example"));
    await userEvent.keyboard("{ArrowDown}");
    expect(await row("Boris Example")).toBeChecked();
  });

  it("shows why Windows gave no list, and reads it again", async () => {
    commandFakes.listCertificatesCmd.mockResolvedValueOnce(
      failed("sign_store", { detail: "Access is denied." })
    );
    openDialog();
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Windows did not give the list of certificates: Access is denied."
    );
    await userEvent.click(screen.getByRole("button", { name: "Read the list again" }));
    expect(await row("Anna Example")).toBeEnabled();
  });

  it("names a certificate that has no name", async () => {
    windowsHas(certificate("", { hash: "1", issuer: "" }));
    openDialog();
    const label = (await screen.findByRole("radio")).closest("label")!;
    expect(label).toHaveTextContent("No nameIssued by No name");
  });

  // ---- what the user reads before the signature ----

  it("signs with a certificate that is over only after a yes", async () => {
    windowsHas(OVER);
    openDialog();
    await userEvent.click(await row("Old Example"));
    expect(screen.getByText(/This certificate ended on 31 March 2024/)).toBeVisible();
    expect(signButton()).toBeDisabled();

    await userEvent.click(
      screen.getByRole("checkbox", { name: "Sign with this certificate anyway" })
    );
    await userEvent.click(signButton());
    await waitFor(() => expect(commandFakes.signCopyCmd).toHaveBeenCalled());
    expect(order().out_of_date_is_fine).toBe(true);
  });

  it("asks again for the date when the user chooses another certificate", async () => {
    const early = certificate("Early Example", { date: "not_yet_valid" });
    windowsHas(OVER, early);
    openDialog();
    await userEvent.click(await row("Old Example"));
    await userEvent.click(screen.getByRole("checkbox"));
    await userEvent.click(await row("Early Example"));
    expect(screen.getByText(/This certificate starts on 1 January 2025/)).toBeVisible();
    expect(screen.getByRole("checkbox")).not.toBeChecked();
    expect(signButton()).toBeDisabled();
  });

  it("asks first when the pending items break an older signature", async () => {
    windowsHas(ANNA);
    documentIsSigned("unchanged");
    addPendingItem();
    openDialog();
    const yes = await screen.findByRole("checkbox", {
      name: "Sign a copy in which the older signature is broken",
    });
    await row("Anna Example");
    expect(signButton()).toBeDisabled();

    await userEvent.click(yes);
    await userEvent.click(signButton());
    await waitFor(() => expect(commandFakes.signCopyCmd).toHaveBeenCalled());
    expect(order().older_may_break).toBe(true);
  });

  // The automatic save wrote the edits into the copy of the user, so nothing is
  // unsaved, and the older signature in that copy is broken already.
  it("asks also when the automatic save has written the edits", async () => {
    const stamp = { size_bytes: 1, modified_ms: 1 };
    const store = useDocuments.getState();
    store.setSavedPath(DOC, "A:\\docs\\contract-2.pdf", stamp);
    store.startTimedSave(DOC, { path: "C:\\work\\base.pdf", stamp, source_stamp: stamp });
    store.finishTimedSave(DOC, {
      basePath: "C:\\work\\base.pdf",
      written: { annotations: [], formValues: null, refs: [] },
      savedAt: 1,
      stamp,
    });
    documentIsSigned("changed");
    openDialog();
    expect(
      await screen.findByRole("checkbox", {
        name: "Sign a copy in which the older signature is broken",
      })
    ).not.toBeChecked();
  });

  it("keeps the older signature right, and asks nothing, when nothing is pending", async () => {
    windowsHas(ANNA);
    documentIsSigned("unchanged");
    openDialog();
    await row("Anna Example");
    await waitFor(() => expect(commandFakes.signatureState).toHaveBeenCalled());
    expect(screen.queryByRole("checkbox")).toBeNull();
    await userEvent.click(signButton());
    await waitFor(() => expect(commandFakes.signCopyCmd).toHaveBeenCalled());
    expect(order()).toMatchObject({ input: DOC, older_may_break: false });
  });

  // ---- the signature ----

  it("signs with the certificate that the user saw, and shows the file", async () => {
    openDialog();
    await userEvent.click(await row("Boris Example"));
    await userEvent.click(signButton());
    expect(await screen.findByText("The signed copy is saved: contract.signed.pdf")).toBeVisible();
    expect(order()).toMatchObject({ certificate: BORIS.hash, target: TARGET });

    await userEvent.click(screen.getByRole("button", { name: "Show in folder" }));
    expect(fakeBridge.revealSavedFile).toHaveBeenCalledWith(TARGET);
  });

  it("says that the signed copy is gone when Show in folder does not find it", async () => {
    fakeBridge.revealSavedFile.mockRejectedValue(new Error("not found"));
    const sayNotFound = vi.fn();
    render(
      <OpenFilesContext.Provider value={{ ...unavailableOpening, sayNotFound }}>
        <SignDialog open docId={DOC} onOpenChange={() => {}} />
      </OpenFilesContext.Provider>,
    );
    await userEvent.click(await row("Boris Example"));
    await userEvent.click(signButton());
    await userEvent.click(await screen.findByRole("button", { name: "Show in folder" }));
    await waitFor(() => expect(sayNotFound).toHaveBeenCalledWith(TARGET));
  });

  it("says that it waits while Windows asks for the PIN, and lets the user leave", async () => {
    windowsHas(ANNA);
    commandFakes.signCopyCmd.mockReturnValue(new Promise(() => {}));
    openDialog();
    await row("Anna Example");
    await userEvent.click(signButton());
    expect(await screen.findByText(/If Windows or your card asks for a PIN/)).toBeVisible();
    expect(signButton()).toBeDisabled();
    expect(await row("Anna Example")).toBeDisabled();
    expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
  });

  it("shows no error when the user closes the PIN window", async () => {
    windowsHas(ANNA);
    commandFakes.signCopyCmd.mockResolvedValue(failed("cancelled"));
    openDialog();
    await row("Anna Example");
    await userEvent.click(signButton());
    await waitFor(() => expect(commandFakes.signCopyCmd).toHaveBeenCalled());
    await waitFor(() => expect(signButton()).toBeEnabled());
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says why there is no signed copy", async () => {
    windowsHas(ANNA);
    commandFakes.signCopyCmd.mockResolvedValue(
      failed("sign_key_refused", { detail: "The card is locked. (0x8010006C)" })
    );
    openDialog();
    await row("Anna Example");
    await userEvent.click(signButton());
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "Windows did not sign with this key: The card is locked. (0x8010006C)"
    );
    expect(alert).toHaveTextContent("No signed copy was made. Your document is unchanged.");
  });

  it("cancels the signature when the dialog or its tab closes", async () => {
    windowsHas(ANNA);
    commandFakes.signCopyCmd.mockReturnValue(new Promise(() => {}));
    const { unmount } = openDialog();
    await row("Anna Example");
    await userEvent.click(signButton());
    await waitFor(() => expect(commandFakes.signCopyCmd).toHaveBeenCalled());
    unmount();
    expect(commandFakes.cancelJob).toHaveBeenCalledWith(order().job_id);
  });

  // ---- the words ----

  // The signature proves that the bytes did not change. Who signed, and what
  // the signature is worth, is not for the app to say.
  it.each(["en-GB", "sk"])("promises nothing about the signature (%s)", async (language) => {
    const { sign, certificate: list } = i18n.getResourceBundle(language, "workspace");
    const errors = Object.entries(i18n.getResourceBundle(language, "errors") as object)
      .filter(([key]) => key.startsWith("sign_"))
      .map(([, text]) => text);
    const words = JSON.stringify([sign, list, errors]);
    expect(words.length).toBeGreaterThan(1000);
    // At the start of a word: "správne" (correctly) holds "právn" (legal).
    expect(words).not.toMatch(
      /(?<!\p{L})(valid|trusted|safe|legal|binding|platn|dôveryh|bezpečn|právn|záväzn)/iu
    );
  });

  it("keeps a name with another direction in a line of its own", async () => {
    windowsHas(certificate("יוסי לוי", { hash: "1" }));
    openDialog();
    const label = (await screen.findByRole("radio")).closest("label")!;
    expect(within(label).getByText("יוסי לוי").tagName).toBe("BDI");
  });
});
