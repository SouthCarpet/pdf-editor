// Plan 177 A6, controller call 31: the last session opens through the one open
// path, so a file that is gone gets the same message as everywhere.
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { useDocuments } from "@/stores/documentStore";
import { resetFakeBridge } from "@/test/fakeTauriBridge";
import { OpenFilesProvider } from "../opening/OpenFilesProvider";
import { SessionRestorePrompt } from "../SessionRestorePrompt";

const DOC = "C:\\in\\zmluva.pdf";
const mocks = vi.hoisted(() => ({ navigate: vi.fn(async () => {}), openDocument: vi.fn() }));

vi.mock("@tanstack/react-router", () => ({ useNavigate: () => mocks.navigate }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({
  commands: {
    openDocument: mocks.openDocument,
    sessionList: async () => ({ status: "ok", data: [{ slot: 0, doc_path: "C:\\in\\zmluva.pdf" }] }),
  },
}));

async function restore() {
  await act(async () => {
    render(<OpenFilesProvider><SessionRestorePrompt /></OpenFilesProvider>);
  });
  await userEvent.click(screen.getByRole("button", { name: i18n.t("common:session.restore") }));
}

beforeEach(async () => {
  resetFakeBridge();
  mocks.navigate.mockClear();
  mocks.openDocument.mockReset();
  useDocuments.setState({ documents: new Map(), activeDocId: null });
  await i18n.changeLanguage("en-GB");
});

it("opens the file of the last session in a tab", async () => {
  mocks.openDocument.mockResolvedValue({ status: "ok", data: { path: DOC, page_count: 2 } });
  await restore();
  expect(useDocuments.getState().documents.get(DOC)?.pageCount).toBe(2);
  expect(mocks.navigate).toHaveBeenCalledWith({
    to: "/workspace/$docId",
    params: { docId: encodeURIComponent(DOC) },
  });
});

it("says that the file of the last session is gone", async () => {
  mocks.openDocument.mockResolvedValue({
    status: "error",
    error: { key: "file_not_found", data: { path: DOC } },
  });
  await restore();
  expect(await screen.findByRole("alert")).toHaveTextContent("does not find “zmluva.pdf”");
  expect(mocks.navigate).not.toHaveBeenCalled();
});
