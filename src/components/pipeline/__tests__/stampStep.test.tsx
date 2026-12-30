// Plan 177 A6, part P, controller call 26: the Stamp step in the editor.
// Oracle: the call and the table of states in the brief.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { startFlowCanvas } from "@/test/flowCanvas";

const fakes = vi.hoisted(() => ({
  pipelinePresetCreate: vi.fn(),
  pipelineRunCmd: vi.fn(),
  listOcrBackends: vi.fn(async () => ({ status: "ok", data: [] })),
  signatureList: vi.fn(),
  signatureRename: vi.fn(),
  open: vi.fn(),
}));
vi.mock("@/bindings", () => ({ commands: fakes }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: fakes.open }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));
vi.mock("@tauri-apps/plugin-fs", () => ({ readFile: async () => new Uint8Array() }));

import { payloadToRust, type NodeKindPayload } from "@/pipeline/nodeKinds";
import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";
import { useSignatureStore } from "@/stores/signatureStore";
import { PipelineEditor } from "../PipelineEditor";

const picture = (id: string, name: string, kind: "stamp" | "signature") => ({
  id,
  name,
  kind,
  file_path: `C:\\library\\${id}.png`,
  width: 40,
  height: 20,
});
const PAID = picture("17-aa", "Paid", "stamp");
const DRAFT = picture("18-bb", "Draft", "stamp");
const MY_NAME = picture("19-cc", "My name", "signature");

const NONE =
  "The step Stamp has no stamp. Select the step and choose one of your saved stamps.";
const GONE =
  "The stamp of the step Stamp is not in the list any more. Select the step and choose another stamp.";

const store = () => usePipelineStore.getState();
const panel = () => screen.getByRole("region", { name: "Settings" });
const sent = () => payloadToRust(store().nodes[0].data.config);

function stampNode(stamp: string): PipelineEditorNode {
  const options = { stamp, spot: "top", width: 0.4, opacity: 0.5, pages: "first" };
  const config = { kind: "stamp", options } as NodeKindPayload;
  return {
    id: "stamp",
    type: "pipeline_node",
    position: { x: 0, y: 0 },
    data: { kind: "stamp", config, label: "Stamp" },
  };
}

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  startFlowCanvas();
  store().reset();
  useSignatureStore.setState({ items: [], error: null, loaded: false });
  fakes.pipelineRunCmd.mockReset();
  fakes.pipelinePresetCreate.mockReset().mockResolvedValue({ status: "ok", data: 1 });
  fakes.signatureList.mockResolvedValue({ status: "ok", data: [PAID, DRAFT, MY_NAME] });
});

async function openWith(stamp: string) {
  const view = render(<PipelineEditor />);
  await waitFor(() => expect(useSignatureStore.getState().items).toHaveLength(3));
  act(() => {
    store().loadGraph([stampNode(stamp)], []);
    store().setSelected("stamp");
  });
  return view;
}

const openRun = async () => {
  await userEvent.click(screen.getByRole("button", { name: "Run" }));
  return screen.getByRole("dialog", { name: "Run pipeline" });
};

describe("a new Stamp step", () => {
  async function addStep() {
    const view = render(<PipelineEditor />);
    const steps = screen.getByRole("region", { name: "Steps" });
    await userEvent.click(within(steps).getByRole("button", { name: "Stamp" }));
    return view;
  }

  it("has no stamp, and Run says so before the user chooses files", async () => {
    const { container } = await addStep();

    expect(container.querySelector("[data-node-text]")).toHaveTextContent("no stamp");
    const dialog = await openRun();
    expect(within(dialog).getByText(NONE)).toBeVisible();
    expect(within(dialog).getByRole("button", { name: "Run on files" })).toBeDisabled();
  });

  it("lists the saved stamps and no signature", async () => {
    await addStep();

    expect(await within(panel()).findByRole("button", { name: "Choose Paid" })).toBeVisible();
    expect(within(panel()).getAllByRole("button", { pressed: false })).toHaveLength(2);
    expect(within(panel()).queryByText("My name")).not.toBeInTheDocument();
  });

  it("says how to make a stamp when none is saved", async () => {
    fakes.signatureList.mockResolvedValue({ status: "ok", data: [] });
    await addStep();

    expect(
      await within(panel()).findByText(
        "No stamps saved yet. Open a document and make one in Edit, Stamp and watermark."
      )
    ).toBeVisible();
  });
});

it("says why the app cannot read the list of stamps", async () => {
  const detail = "os error 5";
  fakes.signatureList.mockResolvedValue({
    status: "error",
    error: { key: "io_error", data: { detail } },
  });
  render(<PipelineEditor />);
  act(() => {
    store().loadGraph([stampNode("17-aa")], []);
    store().setSelected("stamp");
  });

  expect(await within(panel()).findByRole("alert")).toHaveTextContent(detail);
  // Nothing says that the stamp is gone: the app does not know it.
  expect(within(panel()).queryByText(GONE)).not.toBeInTheDocument();
});

describe("the settings", () => {
  it("send the id of the stamp, the place, the width, the opacity and the pages", async () => {
    await openWith("");
    await userEvent.click(within(panel()).getByRole("button", { name: "Choose Draft" }));
    await userEvent.click(within(panel()).getByRole("radio", { name: "Bottom left" }));
    await userEvent.selectOptions(within(panel()).getByLabelText("Pages"), "Last page");

    expect(sent()).toEqual({
      type: "stamp",
      options: { stamp: "18-bb", spot: "bottom_left", width: 0.4, opacity: 0.5, pages: "last" },
    });
  });

  it("a preset holds the id and no path of the picture", async () => {
    await openWith("17-aa");
    await userEvent.click(screen.getByRole("button", { name: "Save preset" }));
    const dialog = screen.getByRole("dialog", { name: "Save preset" });
    await userEvent.type(within(dialog).getByLabelText("Preset name"), "Copy");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));

    await waitFor(() => expect(fakes.pipelinePresetCreate).toHaveBeenCalled());
    const [{ graph_json }] = fakes.pipelinePresetCreate.mock.lastCall!;
    expect(graph_json).toContain("17-aa");
    expect(graph_json).not.toContain("library");
  });

  it("the step shows the new name after the user renames the stamp", async () => {
    const { container } = await openWith("17-aa");
    const step = container.querySelector("[data-node-text]")!;
    expect(step).toHaveTextContent("Paid");
    fakes.signatureRename.mockResolvedValue({ status: "ok", data: { ...PAID, name: "Settled" } });
    await act(() => useSignatureStore.getState().rename("17-aa", "Settled"));

    expect(step).toHaveTextContent("Settled");
  });
});

describe("a preset whose stamp is gone", () => {
  it("opens, and the step and Run say it", async () => {
    const { container } = await openWith("16-old");

    expect(container.querySelector("[data-node-text]")).toHaveTextContent("stamp is gone");
    expect(within(panel()).getByText(GONE)).toBeVisible();
    const dialog = await openRun();
    expect(within(dialog).getByText(GONE)).toBeVisible();
    expect(within(dialog).getByRole("button", { name: "Run on files" })).toBeDisabled();
  });

  it("the id of a signature counts as gone", async () => {
    await openWith("19-cc");

    expect(within(panel()).getByText(GONE)).toBeVisible();
  });
});

it("the run says that the results of signed files have no matching signature", async () => {
  await openWith("17-aa");
  fakes.open.mockResolvedValue(["C:\\a.pdf"]);
  const report = { output_paths: ["C:\\out\\a.pdf"], files_written: 1, success: 1, failed: 0 };
  fakes.pipelineRunCmd.mockResolvedValue({
    status: "ok",
    data: { ...report, signed_inputs: 1, errors: [], warnings: [] },
  });
  const dialog = await openRun();
  await userEvent.click(within(dialog).getByRole("button", { name: "Run on files" }));

  expect(
    await within(dialog).findByText(
      "1 file has a digital signature. The result has other content, so the signature no longer matches it. The signed file stays as it is."
    )
  ).toBeVisible();
});
