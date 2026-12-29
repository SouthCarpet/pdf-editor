// Plan 177 A6, controller call 28: the Compress page sends the choices of the
// user, and it says so in plain words when the new file is not smaller.
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { useJobsStore } from "@/stores/jobsStore";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { CompressTool } from "../CompressTool";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/lib/pickTarget", () => ({ pickTarget: () => Promise.resolve("C:\\out\\small.pdf") }));

const { compressPdfCmd } = vi.hoisted(() => ({ compressPdfCmd: vi.fn() }));
vi.mock("@/bindings", () => ({ commands: { compressPdfCmd } }));

const NOT_SMALLER = "The new file is not smaller than the old one. It is saved anyway.";

async function pickFile() {
  render(<CompressTool />);
  fireEvent.click(screen.getByRole("button", { name: "Open" }));
  await screen.findByTitle("C:\\in\\a.pdf");
}

const runWith = (before_bytes: number, after_bytes: number) => {
  const data = { output_paths: ["C:\\out\\small.pdf"], before_bytes, after_bytes };
  compressPdfCmd.mockResolvedValue({ status: "ok", data });
  fireEvent.click(screen.getByRole("button", { name: "Compress" }));
};

describe("the Compress page", () => {
  beforeEach(async () => {
    resetFakeBridge();
    useJobsStore.setState({ jobs: new Map() });
    compressPdfCmd.mockReset();
    await i18n.changeLanguage("en-GB");
    fakeBridge.pickPaths.mockResolvedValue(["C:\\in\\a.pdf"]);
  });

  it("sends the quality, the resolution and the colours of Custom", async () => {
    await pickFile();
    fireEvent.change(screen.getByRole("combobox", { name: "Preset" }), { target: { value: "custom" } });
    fireEvent.change(screen.getByRole("slider", { name: "Quality" }), { target: { value: "30" } });
    fireEvent.change(screen.getByRole("slider", { name: "Resolution" }), { target: { value: "72" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Colours" }), { target: { value: "grey" } });

    runWith(2000, 1000);

    expect(await screen.findByText("50.0%")).toBeInTheDocument();
    expect(screen.queryByText(NOT_SMALLER)).toBeNull();
    expect(compressPdfCmd).toHaveBeenCalledExactlyOnceWith({
      input: "C:\\in\\a.pdf",
      output: "C:\\out\\small.pdf",
      options: { preset: "custom", quality: 30, dpi: 72, grey: true },
      job_id: expect.any(String),
    });
  });

  it("shows no controls of Custom for a preset", async () => {
    await pickFile();

    expect(screen.queryByRole("slider")).toBeNull();
  });

  it.each([
    [1000, 1000],
    [1000, 1500],
  ])("says that a file of %i bytes did not get smaller with %i bytes", async (before, after) => {
    await pickFile();

    runWith(before, after);

    expect(await screen.findByText(NOT_SMALLER)).toBeInTheDocument();
    expect(screen.queryByText("Saved")).toBeNull();
  });
});
