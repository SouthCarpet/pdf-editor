// Plan 177 A6, controller call 13: every file tool shows its file in the same
// row, takes a drop on the window and says what it did not take.
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ReactElement } from "react";
import i18n from "@/i18n";
import { OpenFilesProvider } from "@/components/opening/OpenFilesProvider";
import { useJobsStore } from "@/stores/jobsStore";
import { emitFileDrop, fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { CompressTool } from "../CompressTool";
import { ConvertExportTool } from "../ConvertExportTool";
import { ExtractTool } from "../ExtractTool";
import { OptimizeTool } from "../OptimizeTool";
import { SplitTool } from "../SplitTool";
import { UnlockTool } from "../UnlockTool";

const mocks = vi.hoisted(() => ({ detect: vi.fn(), openDocument: vi.fn() }));

vi.mock("@tanstack/react-router", () => ({ useNavigate: () => vi.fn(), useSearch: () => ({}) }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({
  commands: {
    detectPdfEncryption: mocks.detect,
    openDocument: mocks.openDocument,
    listOcrBackends: async () => [],
    pageCountCmd: async () => ({ status: "ok", data: 3 }),
  },
}));

const TOOLS: [string, ReactElement, string][] = [
  ["Split", <SplitTool />, "tools:split.run"],
  ["Extract", <ExtractTool />, "tools:extract.run"],
  ["Compress", <CompressTool />, "tools:compress.run"],
  ["Optimise", <OptimizeTool />, "tools:optimize.run"],
  ["Convert", <ConvertExportTool />, "tools:convert_export.run"],
  ["Unlock", <UnlockTool />, "tools:unlock.run"],
];

async function show(tool: ReactElement) {
  const view = render(<OpenFilesProvider>{tool}</OpenFilesProvider>);
  await waitFor(() => expect(fakeBridge.onFileDrop).toHaveBeenCalled());
  return view;
}
const drop = (...paths: string[]) => act(async () => emitFileDrop({ kind: "drop", paths }));

beforeEach(async () => {
  resetFakeBridge();
  mocks.detect.mockReset().mockResolvedValue({ status: "ok", data: false });
  mocks.openDocument.mockReset().mockResolvedValue({ status: "ok", data: { path: "C:\\in\\b.pdf", page_count: 1 } });
  useJobsStore.setState({ jobs: new Map() });
  await i18n.changeLanguage("en-GB");
});

describe.each(TOOLS)("%s", (_name, tool, run) => {
  it("shows the name and the folder of its file, and can let it go", async () => {
    const user = userEvent.setup();
    await show(tool);
    await drop("C:\\Users\\Eva\\Zmluvy\\2026\\Zmluva 100%.pdf");

    const row = screen.getByTitle("C:\\Users\\Eva\\Zmluvy\\2026\\Zmluva 100%.pdf");
    expect(within(row).getByText("Zmluva 100%.pdf, …\\Zmluvy\\2026")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Move/ })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Remove from list: Zmluva 100%.pdf" }));
    expect(screen.queryByTitle(/Zmluva/)).toBeNull();
    expect(screen.getByRole("button", { name: "Open" })).toHaveFocus();
    expect(screen.getByRole("button", { name: i18n.t(run) })).toBeDisabled();
  });

  it("takes one of three files and says so", async () => {
    await show(tool);
    await drop("C:\\in\\a.pdf", "C:\\in\\b.pdf", "C:\\in\\c.pdf");
    expect(screen.getByTitle("C:\\in\\a.pdf")).toBeInTheDocument();
    expect(screen.queryByTitle("C:\\in\\b.pdf")).toBeNull();
    expect(screen.getByText("This tool takes one file at a time. It took “a.pdf”.")).toBeInTheDocument();
    expect(mocks.openDocument).not.toHaveBeenCalled();
  });
});

it("leaves the drops to Open PDF when the tool is gone", async () => {
  const { rerender } = await show(<SplitTool />);
  rerender(<OpenFilesProvider><p>Home</p></OpenFilesProvider>);
  await drop("C:\\in\\b.pdf");
  expect(mocks.openDocument).toHaveBeenCalledExactlyOnceWith("C:\\in\\b.pdf");
});

it("Unlock forgets the answer about a file that left the list", async () => {
  const user = userEvent.setup();
  let answer!: (value: unknown) => void;
  mocks.detect.mockReturnValue(new Promise((resolve) => (answer = resolve)));
  await show(<UnlockTool />);
  await drop("C:\\in\\a.pdf");
  await user.click(screen.getByRole("button", { name: /^Remove from list/ }));
  await act(async () => answer({ status: "ok", data: true }));
  expect(screen.queryByLabelText(i18n.t("tools:unlock.password_label"))).toBeNull();
});
