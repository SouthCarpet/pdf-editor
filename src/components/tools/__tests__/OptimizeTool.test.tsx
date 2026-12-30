import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { OptimizeTool } from "../OptimizeTool";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

vi.mock("@/lib/pickTarget", () => ({
  pickTarget: () => Promise.resolve("A:\\docs\\optimized.pdf"),
}));

const { optimizePdfCmd } = vi.hoisted(() => ({
  optimizePdfCmd: vi.fn(async () => ({ status: "ok", data: { ocr_pages: 0 } })),
}));
vi.mock("@/tauri/commands", () => ({ commands: { optimizePdfCmd } }));

vi.mock("@/hooks/useToolJob", () => ({
  useToolJob: () => ({
    run: (start: (jobId: string) => unknown) => start("job-1"),
    isRunning: false,
  }),
}));

describe("OptimizeTool estimate panel", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  beforeEach(async () => {
    resetFakeBridge();
    await i18n.changeLanguage("sk");
    fakeBridge.pickPaths.mockResolvedValue(["A:\\docs\\report.pdf"]);
    fakeBridge.invokeCommand.mockResolvedValue({
      current_bytes: 4_200_000,
      estimated_bytes: 1_100_000,
      method: "dry_run",
      details: ["temporary output measured"],
    });
  });

  it("renders the measured estimate after a document is selected", async () => {
    vi.useFakeTimers();
    render(<OptimizeTool />);

    fireEvent.click(screen.getByRole("button", { name: "Otvoriť" }));
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.getByText("Počítam odhad...")).toBeInTheDocument();

    await act(async () => {
      vi.advanceTimersByTime(400);
      await Promise.resolve();
    });

    expect(screen.getByText("Odhad: 4,2 MB -> 1,1 MB (-74 %)")).toBeInTheDocument();
    expect(screen.getByText(/Rozdiel: 3,1 MB\. Zmerané skúšobným spustením\./)).toBeInTheDocument();
    expect(fakeBridge.invokeCommand).toHaveBeenCalledWith(
      "estimate_optimize_cmd",
      expect.objectContaining({ args: expect.objectContaining({ input: "A:\\docs\\report.pdf" }) }),
    );
  });

  // Before, the page showed "[object Object]" for an error of Rust.
  it("says in words why there is no estimate", async () => {
    vi.useFakeTimers();
    fakeBridge.invokeCommand.mockRejectedValue({ key: "file_not_found", data: { path: "A:\\docs\\report.pdf" } });
    render(<OptimizeTool />);
    fireEvent.click(screen.getByRole("button", { name: "Otvoriť" }));
    await act(async () => {
      await Promise.resolve();
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(400);
    });
    expect(screen.getByRole("alert")).toHaveTextContent("Súbor sa nenašiel");
  });

  // The size is only right when the estimate does what the run does.
  it("sends the choice for form fields to the estimate and to the run", async () => {
    vi.useFakeTimers();
    render(<OptimizeTool />);
    fireEvent.click(screen.getByRole("button", { name: "Otvoriť" }));
    await act(async () => {
      await Promise.resolve();
    });

    fireEvent.click(screen.getByRole("checkbox", { name: "Sploštiť anotácie" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Zahrnúť polia formulára" }));
    await act(async () => {
      vi.advanceTimersByTime(400);
      await Promise.resolve();
    });
    fireEvent.click(screen.getByRole("button", { name: "Optimalizovať" }));
    await act(async () => {
      await Promise.resolve();
    });

    const choice = { flatten_annotations: true, flatten_include_forms: true };
    expect(fakeBridge.invokeCommand).toHaveBeenLastCalledWith("estimate_optimize_cmd", {
      args: { input: "A:\\docs\\report.pdf", options: expect.objectContaining(choice) },
    });
    expect(optimizePdfCmd).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ options: expect.objectContaining(choice) }),
    );
  });
});

// Plan 177 A6, fix round 1, F5: "the button of the tool is off, with a short
// sentence next to it that says what to choose."
describe("OptimizeTool with no option on", () => {
  beforeEach(async () => {
    resetFakeBridge();
    optimizePdfCmd.mockClear();
    await i18n.changeLanguage("sk");
    fakeBridge.pickPaths.mockResolvedValue(["A:\\docs\\report.pdf"]);
    render(<OptimizeTool />);
    fireEvent.click(screen.getByRole("button", { name: "Otvoriť" }));
    await act(async () => {
      await Promise.resolve();
    });
    for (const box of screen.getAllByRole("checkbox", { checked: true })) fireEvent.click(box);
  });

  const run = () => screen.getByRole("button", { name: "Optimalizovať" });

  it("turns the button off, and the button says why", () => {
    expect(run()).toBeDisabled();
    expect(run()).toHaveAccessibleDescription("Vyberte aspoň jednu možnosť.");
    expect(screen.getByText("Vyberte aspoň jednu možnosť.")).toBeVisible();
    expect(screen.queryByText("Počítam odhad...")).not.toBeInTheDocument();
  });

  it("turns the button on again with one option", () => {
    fireEvent.click(
      screen.getByRole("checkbox", { name: "Odstrániť polia formulára a to, čo je v nich" }),
    );
    expect(run()).toBeEnabled();
    expect(run()).toHaveAccessibleDescription("");
    expect(screen.queryByText("Vyberte aspoň jednu možnosť.")).not.toBeInTheDocument();
  });
});
