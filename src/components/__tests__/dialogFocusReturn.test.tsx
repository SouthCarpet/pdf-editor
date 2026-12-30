// Plan 177 A3, fix round 1, F1: the twelve dialogs of the app, each opened by
// keyboard and closed with Esc, with its Cancel button and with X. The focus
// is then on the element that had it before. Oracle: the class of F1 in the
// fix note. The last test keeps the class of M4 of A4 closed: no modal is
// made by hand.
import { readFileSync, readdirSync } from "node:fs";
import { useState, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import i18n from "@/i18n";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/tauri/windowClose", () => ({
  onWindowCloseRequested: async () => () => {},
  requestWindowClose: async () => {},
}));
const commandFakes = vi.hoisted(() => ({
  autosaveGet: vi.fn(),
  signatureList: vi.fn(),
  pictureOpen: vi.fn(() => new Promise(() => undefined)),
  listOcrBackends: vi.fn(async () => []),
  listOcrLanguages: vi.fn(async () => ({ status: "ok", data: [] })),
}));
vi.mock("@/bindings", () => ({ commands: commandFakes }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-fs", () => ({ readFile: vi.fn(), remove: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));
vi.mock("@/lib/tokens", () => ({ readToken: (_: string, fallback: string) => fallback }));

import { useAppStore } from "@/stores/appStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { useProjectsStore } from "@/stores/projectsStore";
import { useSignedTarget } from "@/stores/signedTargetStore";
import { CloseGuardDialog } from "../CloseGuardDialog";
import { PipelineRunDialog } from "../pipeline/PipelineRunDialog";
import { ConfirmDeleteDialog } from "../projects/ConfirmDeleteDialog";
import { ProjectList } from "../projects/ProjectList";
import { ScanDetectedDialog } from "../ScanDetectedDialog";
import { RecoveryWarningModal } from "../recovery/RecoveryWarningModal";
import { ShortcutSettings } from "../settings/ShortcutSettings";
import { SignedTargetDialog } from "../SignedTargetDialog";
import { DocumentAutosave } from "../workspace/DocumentAutosave";
import { PrintDialog } from "../workspace/PrintDialog";
import { ShortcutOverlay } from "../workspace/ShortcutOverlay";
import { PictureDialog } from "../workspace/tools/PictureDialog";
import { SignaturePanel } from "../workspace/tools/SignaturePanel";

const PDF = "A:\\docs\\a.pdf";

/** A button that opens a dialog which its owner holds, as the app does. */
function Opener({ dialog }: { dialog: (open: boolean, close: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button onClick={() => setOpen(true)}>Open</button>
      {dialog(open, () => setOpen(false))}
    </>
  );
}

function AutosaveOffer() {
  const [shown, setShown] = useState(false);
  return (
    <>
      <button onClick={() => setShown(true)}>Open</button>
      {shown ? <DocumentAutosave path={PDF} /> : null}
    </>
  );
}

function CloseQuestion() {
  return (
    <>
      <button onClick={() => void useCloseGuard.getState().request("tab", [PDF])}>Open</button>
      <CloseGuardDialog />
    </>
  );
}

function SignedTargetQuestion() {
  return (
    <>
      <button onClick={() => void useSignedTarget.getState().ask(PDF, "signed")}>Open</button>
      <SignedTargetDialog />
    </>
  );
}

interface Row {
  name: string;
  ui: () => ReactNode;
  /** The accessible name of the button that opens the dialog. */
  opener: () => string;
  /** Its Cancel button, when it has one. */
  cancel?: () => string;
}

const open = () => "Open";
const cancel = () => i18n.t("common:cancel");

const DIALOGS: Row[] = [
  { name: "CloseGuardDialog", ui: () => <CloseQuestion />, opener: open, cancel },
  { name: "SignedTargetDialog", ui: () => <SignedTargetQuestion />, opener: open, cancel },
  {
    name: "PipelineRunDialog",
    ui: () => <Opener dialog={(shown, close) => <PipelineRunDialog open={shown} onClose={close} />} />,
    opener: open,
  },
  {
    name: "ConfirmDeleteDialog",
    ui: () => (
      <Opener
        dialog={(shown, close) => (
          <ConfirmDeleteDialog open={shown} title="T" body="B" onConfirm={close} onCancel={close} />
        )}
      />
    ),
    opener: open,
    cancel,
  },
  {
    name: "ProjectList (New project)",
    ui: () => {
      const route = createRootRoute({ component: ProjectList });
      const history = createMemoryHistory({ initialEntries: ["/"] });
      return <RouterProvider router={createRouter({ routeTree: route, history })} />;
    },
    opener: () => i18n.t("common:projects.new"),
    cancel,
  },
  {
    name: "RecoveryWarningModal",
    ui: () => (
      <Opener
        dialog={(shown, close) => (
          <RecoveryWarningModal open={shown} onConfirm={close} onCancel={close} />
        )}
      />
    ),
    opener: open,
    cancel,
  },
  {
    name: "ShortcutSettings (Reset all)",
    ui: () => <ShortcutSettings />,
    opener: () => i18n.t("settings:shortcuts.reset_all"),
    cancel: () => i18n.t("settings:shortcuts.cancel"),
  },
  { name: "DocumentAutosave", ui: () => <AutosaveOffer />, opener: open },
  {
    name: "PrintDialog",
    ui: () => (
      <Opener
        dialog={(shown, close) => (
          <PrintDialog open={shown} path={PDF} pageCount={1} onOpenChange={close} />
        )}
      />
    ),
    opener: open,
    cancel,
  },
  {
    name: "ShortcutOverlay",
    ui: () => (
      <Opener dialog={(shown, close) => <ShortcutOverlay open={shown} onOpenChange={close} />} />
    ),
    opener: open,
  },
  {
    name: "ScanDetectedDialog (OCR options)",
    ui: () => (
      <Opener
        dialog={(shown, close) => (
          <ScanDetectedDialog open={shown} pageIndex={0} pageIsImage onClose={close} onRunOcr={close} />
        )}
      />
    ),
    opener: open,
    cancel,
  },
  {
    name: "PictureDialog",
    ui: () => (
      <Opener
        dialog={(shown, close) =>
          shown && <PictureDialog path="A:\\a.png" kind="stamp" onClose={close} onStored={close} />
        }
      />
    ),
    opener: open,
    cancel,
  },
  {
    name: "SignaturePanel (drawing)",
    ui: () => <SignaturePanel onChoose={vi.fn()} onDeleted={vi.fn()} />,
    opener: () => i18n.t("workspace:signature.draw"),
    cancel: () => i18n.t("workspace:signature.drawing.cancel"),
  },
];

type Close = "Esc" | "Cancel" | "X";

const CASES = DIALOGS.flatMap((row) =>
  (["Esc", ...(row.cancel ? (["Cancel"] as const) : []), "X"] as Close[]).map((how) => ({
    ...row,
    how,
  })),
);

async function close(how: Close, row: Row, user: ReturnType<typeof userEvent.setup>) {
  if (how === "Esc") return user.keyboard("{Escape}");
  const buttons = within(screen.getByRole("dialog"));
  // X is the last button of each dialog; a Cancel button comes before it.
  if (how === "X") return user.click(buttons.getAllByRole("button").at(-1)!);
  return user.click(buttons.getAllByRole("button", { name: row.cancel!() })[0]);
}

/** The sources of the app that are no tests, from `src`. */
const sources = () =>
  readdirSync("src", { recursive: true, encoding: "utf8" })
    .map((file) => file.replace(/\\/g, "/"))
    .filter((file) => file.endsWith(".tsx") && !file.includes("__tests__/") && !file.includes(".test."));

describe("a modal", () => {
  it("is never made by hand: only `components/ui` says aria-modal", () => {
    const handMade = sources().filter(
      (file) => !file.startsWith("components/ui/") && /aria-modal|k-modal-root/.test(readFileSync(`src/${file}`, "utf8")),
    );
    expect(sources()).toContain("components/ScanDetectedDialog.tsx");
    expect(handMade).toEqual([]);
  });
});

// The slider of the OCR dialog measures itself; jsdom has no ResizeObserver.
vi.stubGlobal(
  "ResizeObserver",
  class {
    observe() {}
    unobserve() {}
    disconnect() {}
  },
);

describe("each dialog of the app gives the focus back", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en-GB");
    commandFakes.autosaveGet.mockResolvedValue({
      status: "ok",
      data: JSON.stringify({
        v: 1,
        savedAt: 1,
        annotations: [],
        filledMarks: { key: "k", ids: [], fieldIdByClientId: {} },
      }),
    });
    commandFakes.signatureList.mockResolvedValue({ status: "ok", data: [] });
    useAppStore.setState({ shortcuts: { "tool-merge": { key: "m", ctrl: true, shift: false } } });
    useProjectsStore.setState({ projects: [], loading: false, refresh: vi.fn(async () => {}) });
    useCloseGuard.setState({ pending: null });
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  });

  afterEach(() => {
    vi.restoreAllMocks();
    useAppStore.setState({ shortcuts: {} });
  });

  it.each(CASES)("$name, closed with $how", async (row) => {
    const user = userEvent.setup();
    render(<main tabIndex={-1}>{row.ui()}</main>);
    const opener = await screen.findByRole("button", { name: row.opener() });
    opener.focus();
    await user.keyboard("{Enter}");
    const dialog = await screen.findByRole("dialog");
    await waitFor(() => expect(dialog).toContainElement(document.activeElement as HTMLElement));

    await close(row.how, row, user);

    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(opener).toHaveFocus());
  });
});
