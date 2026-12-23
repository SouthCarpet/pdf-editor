// Plan 177 A3, P2, mechanism M3: the dialog offers the languages that Rust
// finds, never a fixed list. Oracle: the brief, "When eng is absent, the
// default becomes the first installed language, and the user sees which one".
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import i18n from "@/i18n";

const { listOcrBackends, listOcrLanguages } = vi.hoisted(() => ({
  listOcrBackends: vi.fn(),
  listOcrLanguages: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: { listOcrBackends, listOcrLanguages } }));

import { useOcrBackendsStore } from "@/stores/ocrBackendsStore";
import { ScanDetectedDialog } from "../ScanDetectedDialog";

function engines(tesseract: string[], rapidocr: string[] = ["eng", "slk"]) {
  const engine = (id: string, display_name: string, supported_languages: string[]) => ({
    id,
    display_name,
    supported_languages,
    supports_multi_language: true,
    available: true,
    unavailable_reason: null,
  });
  listOcrBackends.mockResolvedValue([
    engine("tesseract", "Tesseract", tesseract),
    engine("rapidocr", "RapidOCR", rapidocr),
  ]);
}

function renderDialog() {
  const onRunOcr = vi.fn();
  const root = createRootRoute();
  const page = (path: string, component: () => React.ReactNode) =>
    createRoute({ getParentRoute: () => root, path, component });
  const router = createRouter({
    routeTree: root.addChildren([
      page("/", () => <ScanDetectedDialog open onClose={() => {}} onRunOcr={onRunOcr} />),
      page("/settings", () => <p>Settings page</p>),
    ]),
    history: createMemoryHistory({ initialEntries: ["/"] }),
  });
  render(<RouterProvider router={router as never} />);
  return onRunOcr;
}

const language = (code: string) => screen.findByRole("button", { name: code });
const run = () => screen.findByRole("button", { name: "Run OCR" });

// The slider measures itself; jsdom has no ResizeObserver.
vi.stubGlobal(
  "ResizeObserver",
  class {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
);

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  vi.clearAllMocks();
  listOcrLanguages.mockResolvedValue({ status: "ok", data: [] });
  useOcrBackendsStore.setState(useOcrBackendsStore.getInitialState(), true);
});

describe("ScanDetectedDialog languages", () => {
  it("offers only the languages that are installed", async () => {
    engines(["eng", "fra"]);
    renderDialog();

    expect(await language("fra")).toHaveAttribute("aria-pressed", "false");
    expect(await language("eng")).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByRole("button", { name: "slk" })).toBeNull();
    expect(screen.queryByText(/English is not installed/)).toBeNull();
  });

  it("selects the first language and says so when English is absent", async () => {
    const user = userEvent.setup();
    engines(["ces", "fra"]);
    const onRunOcr = renderDialog();

    expect(
      await screen.findByText("English is not installed. The language ces is selected.")
    ).toBeInTheDocument();
    expect(await language("ces")).toHaveAttribute("aria-pressed", "true");

    await user.click(await run());
    expect(onRunOcr).toHaveBeenCalledWith(expect.objectContaining({ languages: ["ces"] }));
  });

  it("runs nothing and links to Components when no language is installed", async () => {
    const user = userEvent.setup();
    engines([]);
    renderDialog();

    expect(await screen.findByText(/No OCR language is installed\./)).toBeInTheDocument();
    expect(await run()).toBeDisabled();

    await user.click(screen.getByRole("link", { name: "Open Settings, Components" }));
    expect(await screen.findByText("Settings page")).toBeInTheDocument();
  });

  it("keeps a selected language that the other engine has too", async () => {
    const user = userEvent.setup();
    engines(["eng", "fra", "slk"]);
    const onRunOcr = renderDialog();
    await user.click(await language("slk"));
    await user.click(await language("fra"));

    await user.selectOptions(screen.getByRole("combobox", { name: "OCR engine" }), "rapidocr");
    await user.click(await run());

    expect(onRunOcr).toHaveBeenCalledWith(
      expect.objectContaining({ engine: "rapidocr", languages: ["eng", "slk"] })
    );
  });
});
