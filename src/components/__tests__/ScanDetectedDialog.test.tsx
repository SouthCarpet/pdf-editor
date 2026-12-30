// Plan 177 A3, P2, mechanism M3: the dialog offers the languages that Rust
// finds, never a fixed list. Oracle: the brief, "When eng is absent, the
// default becomes the first installed language, and the user sees which one".
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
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

import { useAppStore } from "@/stores/appStore";
import { useOcrBackendsStore } from "@/stores/ocrBackendsStore";
import { ScanDetectedDialog } from "../ScanDetectedDialog";

function engines(tesseract: string[], rapidocr: string[] = ["eng", "slk"]) {
  const engine = (id: string, display_name: string, supported_languages: string[]) => ({
    id,
    display_name,
    supported_languages,
    supports_multi_language: true,
    available: true,
  });
  listOcrBackends.mockResolvedValue([
    engine("tesseract", "Tesseract", tesseract),
    engine("rapidocr", "RapidOCR", rapidocr),
  ]);
}

interface Shown {
  pageIndex?: number;
  pageIsImage?: boolean | null;
  onClose?: () => void;
}

function renderDialog({ pageIndex = 1, pageIsImage = true, onClose = () => {} }: Shown = {}) {
  const onRunOcr = vi.fn();
  const root = createRootRoute();
  const page = (path: string, component: () => React.ReactNode) =>
    createRoute({ getParentRoute: () => root, path, component });
  const router = createRouter({
    routeTree: root.addChildren([
      page("/", () => (
        <>
          <button type="button">Behind the dialog</button>
          <ScanDetectedDialog
            open
            pageIndex={pageIndex}
            pageIsImage={pageIsImage}
            onClose={onClose}
            onRunOcr={onRunOcr}
          />
        </>
      )),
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
  useAppStore.setState({ ocrLanguage: null });
});

// Plan 177 A4, Step 3: this page or the whole document.
describe("ScanDetectedDialog pages", () => {
  const thisPage = () => screen.findByRole("radio", { name: "This page (2)" });
  const wholeDocument = () => screen.getByRole("radio", { name: "Whole document" });

  it("starts with the page on screen when it is an image", async () => {
    const user = userEvent.setup();
    engines(["eng"]);
    const onRunOcr = renderDialog();

    expect(await thisPage()).toBeChecked();
    await language("eng");
    await user.click(await run());
    expect(onRunOcr).toHaveBeenCalledWith(expect.objectContaining({ pages: { page: 1 } }));
  });

  it("reads only the scanned pages of the whole document", async () => {
    const user = userEvent.setup();
    engines(["eng"]);
    const onRunOcr = renderDialog();
    await thisPage();
    await language("eng");
    await user.click(wholeDocument());
    await user.click(await run());

    expect(onRunOcr).toHaveBeenCalledWith(expect.objectContaining({ pages: "image_pages" }));
  });

  it("does not offer this page when it is no image, and says why", async () => {
    const user = userEvent.setup();
    engines(["eng"]);
    const onRunOcr = renderDialog({ pageIsImage: false });

    expect(await thisPage()).toBeDisabled();
    expect(wholeDocument()).toBeChecked();
    expect(
      screen.getByText("Page 2 is not a scan, or it already has a text layer."),
    ).toBeInTheDocument();
    await language("eng");
    await user.click(await run());
    expect(onRunOcr).toHaveBeenCalledWith(expect.objectContaining({ pages: "image_pages" }));
  });
});

// Plan 177 A4, fix round 1, L1: "not known yet" is not "no".
describe("ScanDetectedDialog before the page check answers", () => {
  it("has this page selected, says nothing about it, and waits with Start", async () => {
    engines(["eng"]);
    const onRunOcr = renderDialog({ pageIsImage: null });
    await language("eng");

    const thisPage = screen.getByRole("radio", { name: "This page (2)" });
    expect(thisPage).toBeChecked();
    expect(thisPage).toBeEnabled();
    expect(screen.queryByText(/is not a scan/)).toBeNull();
    expect(await run()).toBeDisabled();
    expect(onRunOcr).not.toHaveBeenCalled();
  });
});

// Plan 177 A4, fix round 1, M4: the dialog keeps the focus, as each dialog of
// the app does. `dialogFocusReturn.test.tsx` has the way back to the opener.
describe("ScanDetectedDialog keyboard", () => {
  it("takes the focus and keeps Tab and Shift+Tab inside", async () => {
    const user = userEvent.setup();
    engines(["eng"]);
    renderDialog();
    const dialog = await screen.findByRole("dialog", { name: "Run OCR" });
    await language("eng");
    await waitFor(() => expect(dialog).toContainElement(document.activeElement as HTMLElement));

    for (const shift of [false, true]) {
      for (let press = 0; press < 12; press += 1) {
        await user.tab({ shift });
        expect(dialog).toContainElement(document.activeElement as HTMLElement);
      }
    }
  });

  it.each([
    ["Escape", (user: ReturnType<typeof userEvent.setup>) => user.keyboard("{Escape}")],
    ["Cancel", (user: ReturnType<typeof userEvent.setup>) => user.click(screen.getByRole("button", { name: "Cancel" }))],
    ["X", (user: ReturnType<typeof userEvent.setup>) => user.click(screen.getByRole("button", { name: "Close" }))],
  ])("closes on %s and starts no run", async (_name, close) => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    engines(["eng"]);
    const onRunOcr = renderDialog({ onClose });
    await language("eng");

    await close(user);

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onRunOcr).not.toHaveBeenCalled();
  });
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

  it("starts with the last used languages", async () => {
    useAppStore.setState({ ocrLanguage: "slk+fra" });
    engines(["eng", "fra", "slk"]);
    renderDialog();

    expect(await language("slk")).toHaveAttribute("aria-pressed", "true");
    expect(await language("fra")).toHaveAttribute("aria-pressed", "true");
    expect(await language("eng")).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryByText(/English is not installed/)).toBeNull();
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

// Plan 177 A6, controller call 36: only the body scrolls in a small window.
it("keeps its buttons and its title outside of the part that scrolls", async () => {
  engines(["eng"]);
  renderDialog();
  const languages = await screen.findByText("Languages");
  const scrolled = languages.closest(".overflow-y-auto")!;

  expect(scrolled).not.toContainElement(screen.getByRole("button", { name: "Run OCR" }));
  expect(scrolled).not.toContainElement(screen.getByRole("button", { name: "Cancel" }));
  expect(scrolled).not.toContainElement(screen.getByRole("heading"));
});
