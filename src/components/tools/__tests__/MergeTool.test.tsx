// Plan 177 A6, controller call 13 (spec 6.6): the order of the rows is the
// order of the pages. The list on the screen, the numbers and the paths that
// Rust gets are compared, after "Up", "Down", a drag and a removal.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { OpenFilesProvider } from "@/components/opening/OpenFilesProvider";
import { useJobsStore } from "@/stores/jobsStore";
import { emitFileDrop, fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { MergeTool } from "../MergeTool";

const mocks = vi.hoisted(() => ({ merge: vi.fn(), openDocument: vi.fn() }));

vi.mock("@tanstack/react-router", () => ({ useNavigate: () => vi.fn() }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({
  commands: { mergePdfsCmd: mocks.merge, openDocument: mocks.openDocument },
}));
vi.mock("@/lib/pickTarget", () => ({ pickTarget: async () => "C:\\out\\merged.pdf" }));

const paths = (...names: string[]) => names.map((name) => `C:\\in\\${name}.pdf`);

async function show(files: string[]) {
  render(
    <OpenFilesProvider>
      <MergeTool />
    </OpenFilesProvider>,
  );
  await waitFor(() => expect(fakeBridge.onFileDrop).toHaveBeenCalled());
  await add(files);
}

async function add(files: string[]) {
  const before = rows().length;
  fakeBridge.pickPaths.mockResolvedValue(files);
  fireEvent.click(screen.getByRole("button", { name: "Open" }));
  await waitFor(() => expect(rows()).toHaveLength(before + files.length));
}

const rows = () => {
  const lists = screen.queryAllByRole("list").filter((list) => list.getAttribute("aria-label") === null);
  return lists.flatMap((list) => within(list).queryAllByRole("listitem"));
};
/** "1 a.pdf": the number and the name of each row, from the top. */
const shown = () =>
  rows().map((row) => {
    const [place] = within(row).getAllByText(/^\d+$/);
    return `${place.textContent} ${row.querySelector(".k-sr-only")!.textContent!.split(",")[0]}`;
  });
const button = (row: number, name: RegExp) => within(rows()[row]).queryByRole("button", { name });
const up = (row: number) => button(row, /^Move up/);
const down = (row: number) => button(row, /^Move down/);
const spoken = () => document.querySelector("[aria-live=polite].k-sr-only")!.textContent;

/** The paths that Rust got, in their order. */
async function sent(): Promise<string[]> {
  fireEvent.click(screen.getByRole("button", { name: "Merge" }));
  await waitFor(() => expect(mocks.merge).toHaveBeenCalledOnce());
  return mocks.merge.mock.calls[0][0].inputs;
}

/** Each row is 40 high: row 0 is at 0 to 40. */
function layOutRows() {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const row = this.parentElement ? Array.from(this.parentElement.children).indexOf(this) : 0;
    return new DOMRect(0, row * 40, 400, 40);
  });
}
const grip = (row: number) => rows()[row].querySelector("[data-row-grip]")!;

beforeEach(async () => {
  resetFakeBridge();
  vi.restoreAllMocks();
  mocks.merge.mockReset().mockResolvedValue({ status: "ok", data: { output_paths: [] } });
  mocks.openDocument.mockReset();
  useJobsStore.setState({ jobs: new Map() });
  Element.prototype.setPointerCapture = vi.fn();
  Element.prototype.scrollIntoView = vi.fn();
  await i18n.changeLanguage("en-GB");
});

describe("the order of the files", () => {
  it("merge_rows_move_up_down", async () => {
    const user = userEvent.setup();
    await show(paths("a", "b", "c", "d", "Contract"));
    expect(shown()).toEqual(["1 a.pdf", "2 b.pdf", "3 c.pdf", "4 d.pdf", "5 Contract.pdf"]);
    expect(up(0)).toBeNull();
    expect(down(0)).not.toBeNull();
    expect(up(4)).not.toBeNull();
    expect(down(4)).toBeNull();

    up(4)!.focus();
    await user.keyboard("{Enter}{Enter}{Enter}");
    expect(shown()).toEqual(["1 a.pdf", "2 Contract.pdf", "3 b.pdf", "4 c.pdf", "5 d.pdf"]);
    expect(up(1)).toHaveFocus();
    expect(spoken()).toBe("Contract.pdf, 2 of 5");

    // The first row has no "Up", so the focus goes to its "Down".
    await user.keyboard("{Enter}");
    expect(shown()).toEqual(["1 Contract.pdf", "2 a.pdf", "3 b.pdf", "4 c.pdf", "5 d.pdf"]);
    expect(down(0)).toHaveFocus();
    expect(await sent()).toEqual(paths("Contract", "a", "b", "c", "d"));
  });

  it("gives the focus to the other button at each end of the list", async () => {
    const user = userEvent.setup();
    await show(paths("a", "b"));
    await user.click(up(1)!);
    expect(down(0)).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(up(1)).toHaveFocus();
    expect(shown()).toEqual(["1 a.pdf", "2 b.pdf"]);
  });

  it("moves and removes the row, also when two rows hold the same file", async () => {
    const user = userEvent.setup();
    await show(paths("a", "b", "a", "c"));
    await user.click(down(2)!);
    expect(shown()).toEqual(["1 a.pdf", "2 b.pdf", "3 c.pdf", "4 a.pdf"]);
    await user.click(button(0, /^Remove from list/)!);
    expect(shown()).toEqual(["1 b.pdf", "2 c.pdf", "3 a.pdf"]);
    expect(await sent()).toEqual(paths("b", "c", "a"));
  });

  it.each([
    ["down past two rows", 0, 105, ["b", "c", "a", "d"]],
    ["to the end", 0, 500, ["b", "c", "d", "a"]],
    ["to the start", 2, -30, ["c", "a", "b", "d"]],
    ["up past one row", 3, 95, ["a", "b", "d", "c"]],
    ["back to its own place", 1, 65, ["a", "b", "c", "d"]],
  ])("follows a drag %s", async (_name, row, y, order) => {
    await show(paths("a", "b", "c", "d"));
    layOutRows();
    fireEvent.pointerDown(grip(row), { button: 0, clientY: row * 40 + 20 });
    fireEvent.pointerMove(grip(row), { clientY: y });
    fireEvent.pointerUp(grip(row), { clientY: y });
    expect(shown()).toEqual(order.map((name, i) => `${i + 1} ${name}.pdf`));
    expect(await sent()).toEqual(paths(...order));
  });

  it("stays when Windows breaks off a drag", async () => {
    await show(paths("a", "b", "c"));
    layOutRows();
    fireEvent.pointerDown(grip(0), { button: 0, clientY: 20 });
    fireEvent.pointerMove(grip(0), { clientY: 200 });
    fireEvent.pointerCancel(grip(0));
    fireEvent.pointerUp(grip(0), { clientY: 200 });
    expect(shown()).toEqual(["1 a.pdf", "2 b.pdf", "3 c.pdf"]);
  });

  it("does not change for a run that has started", async () => {
    const user = userEvent.setup();
    mocks.merge.mockReturnValue(new Promise(() => {}));
    await show(paths("a", "b", "c"));
    const inputs = await sent();
    await user.click(down(0)!);
    expect(shown()).toEqual(["1 b.pdf", "2 a.pdf", "3 c.pdf"]);
    expect(inputs).toEqual(paths("a", "b", "c"));
    const [job] = useJobsStore.getState().jobs.values();
    expect(job.inputPaths).toEqual(paths("a", "b", "c"));
  });
});

describe("the number of files", () => {
  it("one file has nowhere to move, and the page asks for a second one", async () => {
    await show(paths("a"));
    expect(shown()).toEqual(["1 a.pdf"]);
    expect(up(0)).toBeNull();
    expect(down(0)).toBeNull();
    expect(grip(0)).toBeNull();
    expect(screen.getByRole("button", { name: "Merge" })).toBeDisabled();
    expect(screen.getByText("Add at least two files.")).toBeInTheDocument();
    await add(paths("b"));
    expect(screen.getByRole("button", { name: "Merge" })).toBeEnabled();
    expect(screen.queryByText("Add at least two files.")).toBeNull();
  });

  it("sixty files are all in the list and all go to Rust", async () => {
    const files = paths(...Array.from({ length: 60 }, (_, i) => `file-${i + 1}`));
    await show(files);
    expect(rows()).toHaveLength(60);
    expect(shown()[59]).toBe("60 file-60.pdf");
    expect(await sent()).toEqual(files);
  });

  it("gives the focus to the button for files when the last row goes", async () => {
    const user = userEvent.setup();
    await show(paths("a", "b"));
    await user.click(button(1, /^Remove from list/)!);
    expect(button(0, /^Remove from list/)).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(rows()).toHaveLength(0);
    expect(screen.getByRole("button", { name: "Open" })).toHaveFocus();
  });
});

describe("a drop on the window", () => {
  it("adds the files to the list and opens no tab", async () => {
    await show(paths("a"));
    act(() => emitFileDrop({ kind: "over" }));
    expect(screen.getByText("Drop files to add them here")).toBeInTheDocument();
    expect(screen.queryByText("Drop PDFs to open")).toBeNull();
    act(() => emitFileDrop({ kind: "drop", paths: [...paths("b"), "C:\\in\\SCAN.PDF"] }));
    expect(shown()).toEqual(["1 a.pdf", "2 b.pdf", "3 SCAN.PDF"]);
    expect(mocks.openDocument).not.toHaveBeenCalled();
  });

  it.each([
    [["photo.png"], "“photo.png” was not added. Only PDF files can be added here."],
    [["photo.png", "text.docx"], "2 files were not added. Only PDF files can be added here."],
  ])("names %j, which do not fit, and takes the others", async (wrong, text) => {
    await show(paths("a"));
    act(() => emitFileDrop({ kind: "drop", paths: [...wrong.map((name) => `C:\\in\\${name}`), ...paths("b")] }));
    expect(shown()).toEqual(["1 a.pdf", "2 b.pdf"]);
    expect(screen.getByRole("status")).toHaveTextContent(text);
    act(() => emitFileDrop({ kind: "drop", paths: paths("c") }));
    expect(screen.queryByRole("status")).toBeNull();
  });
});
