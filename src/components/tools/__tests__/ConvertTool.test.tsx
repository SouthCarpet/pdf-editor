// Plan 177 A6, controller call 15 (spec 6.6): one Convert tool with two
// directions, and the two addresses of 1.1.0 lead to the right one. The routes
// of the app run here; only the frame around the page is left out.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
  type AnyRoute,
} from "@tanstack/react-router";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { OpenFilesProvider } from "@/components/opening/OpenFilesProvider";
import { Route as ConvertRoute } from "@/routes/tools/convert/index";
import { Route as OldExportRoute } from "@/routes/tools/convert/export";
import { Route as OldImportRoute } from "@/routes/tools/convert/import";
import { useJobsStore } from "@/stores/jobsStore";
import { emitFileDrop, fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";

const mocks = vi.hoisted(() => ({ toOther: vi.fn(), toPdf: vi.fn(), cancelJob: vi.fn() }));

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/lib/pickTarget", () => ({ pickTarget: async () => "C:\\out\\converted.pdf" }));
vi.mock("@/bindings", () => ({
  commands: {
    convertPdfExportCmd: mocks.toOther,
    convertToPdfCmd: mocks.toPdf,
    cancelJob: mocks.cancelJob,
    pageCountCmd: async () => ({ status: "ok", data: 3 }),
  },
}));

const EXPORT = "PDF to another format";
const IMPORT = "Another format to PDF";
const PDF = "C:\\docs\\Zmluva č. 1 100%.pdf";
const PHOTO = "C:\\docs\\photo.png";

async function open(address: string) {
  const root = createRootRoute({
    component: () => (
      <OpenFilesProvider>
        <Outlet />
      </OpenFilesProvider>
    ),
  });
  const home = createRoute({ getParentRoute: () => root, path: "/", component: () => <p>Home</p> });
  // As `routeTree.gen.ts` puts them into the tree. Their types know the tree of
  // the app, not this small one.
  const under = (path: string) => ({ id: path, path, getParentRoute: () => root }) as never;
  const convert = [
    ConvertRoute.update(under("/tools/convert/")),
    OldExportRoute.update(under("/tools/convert/export")),
    OldImportRoute.update(under("/tools/convert/import")),
  ];
  const history = createMemoryHistory({ initialEntries: ["/"] });
  const routeTree = root.addChildren([home, ...convert] as never) as unknown as AnyRoute;
  const router = createRouter({ routeTree, history });
  render(<RouterProvider router={router} />);
  await screen.findByText("Home");
  act(() => history.push(address));
  await screen.findByRole("heading", { level: 1, name: "Convert" });
  await waitFor(() => expect(fakeBridge.onFileDrop).toHaveBeenCalled());
  return { router, history };
}

const direction = (name: string) => screen.getByRole("radio", { name });
const drop = (...paths: string[]) => act(async () => emitFileDrop({ kind: "drop", paths }));
const run = () => screen.getByRole("button", { name: "Convert" });

beforeEach(async () => {
  resetFakeBridge();
  for (const command of [mocks.toOther, mocks.toPdf]) {
    command.mockReset().mockResolvedValue({ status: "ok", data: { output_paths: [] } });
  }
  mocks.cancelJob.mockReset().mockResolvedValue({ status: "ok", data: null });
  useJobsStore.setState({ jobs: new Map() });
  await i18n.changeLanguage("en-GB");
});

describe("the Convert tool", () => {
  it("convert_tool_has_two_modes", async () => {
    const user = userEvent.setup();
    await open("/tools/convert");
    const choice = screen.getByRole("radiogroup", { name: "Direction" });
    const names = within(choice).getAllByRole("radio").map((radio) => radio.closest("label")!.textContent);
    expect(names).toEqual([EXPORT, IMPORT]);

    // From a PDF: one file, a format, a folder for the result.
    expect(direction(EXPORT)).toBeChecked();
    expect(screen.getByLabelText("Output format")).toBeInTheDocument();
    await drop(PDF);
    fakeBridge.pickPaths.mockResolvedValue(["C:\\out"]);
    await user.click(run());
    await waitFor(() => expect(mocks.toOther).toHaveBeenCalledOnce());
    expect(mocks.toOther.mock.calls[0][0]).toMatchObject({ input: PDF, out_dir: "C:\\out" });

    // To a PDF: many files, the page around a picture, one new PDF.
    await user.click(direction(IMPORT));
    expect(await screen.findByRole("radio", { name: IMPORT })).toBeChecked();
    expect(screen.queryByLabelText("Output format")).toBeNull();
    await drop(PHOTO, "C:\\docs\\scan.tif");
    expect(screen.getByLabelText("Page size")).toBeInTheDocument();
    await user.click(run());
    await waitFor(() => expect(mocks.toPdf).toHaveBeenCalledOnce());
    expect(mocks.toPdf.mock.calls[0][0]).toMatchObject({
      inputs: [PHOTO, "C:\\docs\\scan.tif"],
      output: "C:\\out\\converted.pdf",
    });
    // One list holds the runs of both directions, under the ids of 1.1.0.
    const jobs = Array.from(useJobsStore.getState().jobs.values());
    expect(jobs.map((job) => job.toolId)).toEqual(["convert_export", "convert_import"]);
  });

  it("keeps the files and the options of the direction that you leave", async () => {
    const user = userEvent.setup();
    await open("/tools/convert");
    await drop(PDF);
    fireEvent.change(screen.getByLabelText("Output format"), { target: { value: "txt" } });
    await user.click(direction(IMPORT));
    await drop(PHOTO);
    await user.click(direction(EXPORT));
    expect(await screen.findByTitle(PDF)).toBeInTheDocument();
    expect(screen.getByLabelText("Output format")).toHaveValue("txt");
    await user.click(direction(IMPORT));
    expect(await screen.findByTitle(PHOTO)).toBeInTheDocument();
  });

  it("lets you cancel a run after a look at the other direction", async () => {
    const user = userEvent.setup();
    mocks.toOther.mockReturnValue(new Promise(() => {}));
    await open(`/tools/convert?file=${encodeURIComponent(PDF)}`);
    fakeBridge.pickPaths.mockResolvedValue(["C:\\out"]);
    await user.click(run());
    await screen.findByRole("button", { name: /^Cancel:/ });
    await user.click(direction(IMPORT));
    await user.click(direction(EXPORT));
    await user.click(await screen.findByRole("button", { name: /^Cancel:/ }));
    const [id] = useJobsStore.getState().jobs.keys();
    expect(mocks.cancelJob).toHaveBeenCalledExactlyOnceWith(id);
  });

  it.each([
    [EXPORT, PHOTO, `“photo.png” was not added. This direction starts with a PDF. For a picture or an Office document, choose “${IMPORT}”.`],
    [IMPORT, PDF, `“Zmluva č. 1 100%.pdf” was not added. This direction takes pictures, Office documents, HTML, text and EPUB. For a PDF, choose “${EXPORT}”.`],
  ])("%s refuses %s and names the other direction", async (name, path, text) => {
    const user = userEvent.setup();
    await open("/tools/convert");
    await user.click(direction(name));
    await drop(path);
    expect(await screen.findByText(text)).toBeInTheDocument();
    expect(screen.queryByTitle(path)).toBeNull();
    expect(run()).toBeDisabled();
  });
});

describe("the addresses", () => {
  it.each([
    ["/tools/convert/export", EXPORT, null],
    ["/tools/convert/import", IMPORT, null],
    [`/tools/convert/export?file=${encodeURIComponent(PDF)}`, EXPORT, PDF],
    [`/tools/convert/import?file=${encodeURIComponent(PHOTO)}`, IMPORT, PHOTO],
  ])("old_convert_address_opens_the_right_direction: %s", async (address, name, file) => {
    const { router, history } = await open(address);
    expect(direction(name)).toBeChecked();
    expect(router.state.location.pathname).toBe("/tools/convert");
    if (file !== null) expect(screen.getByTitle(file)).toBeInTheDocument();
    // Back goes to the page before, not to the old address and here again.
    act(() => history.back());
    expect(await screen.findByText("Home")).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/");
  });

  it("Back leaves the tool after a change of the direction", async () => {
    const user = userEvent.setup();
    const { history } = await open("/tools/convert");
    await user.click(direction(IMPORT));
    await waitFor(() => expect(direction(IMPORT)).toBeChecked());
    act(() => history.back());
    expect(await screen.findByText("Home")).toBeInTheDocument();
  });
});
