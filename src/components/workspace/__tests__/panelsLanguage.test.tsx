// Plan 177 A3, part P1b: the annotation panel and a tool option follow a
// change of the language while they are open, and the entered values stay.
// Oracle: the row "The language changes while a tool ... or the annotation
// panel is open" of the brief.
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";

vi.mock("@/bindings", () => ({
  commands: new Proxy({}, { get: () => async () => ({ status: "ok", data: null }) }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

import { WatermarkOptions } from "@/components/tools/options/WatermarkOptions";
import { DEFAULT_WATERMARK_OPTIONS } from "@/components/tools/options/defaults";
import { ProgressList } from "@/components/ProgressList";
import { useAnnotations } from "@/stores/annotationsStore";
import { useJobsStore } from "@/stores/jobsStore";
import { EditAnnotationsPanel } from "../tools/EditAnnotationsPanel";

beforeAll(() => {
  // jsdom has no ResizeObserver; the Radix slider of the panel needs one.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
});

const inLanguage = (language: string) => act(() => i18n.changeLanguage(language));

beforeEach(async () => {
  await i18n.changeLanguage("sk");
  useAnnotations.setState({ byDoc: {}, mode: "note" });
  useJobsStore.setState({ jobs: new Map() });
});

describe("the open annotation panel and the language", () => {
  const panel = () => <EditAnnotationsPanel docPath="a.pdf" />;

  it("rewrites its texts and keeps the mode and the entered contents", async () => {
    const user = userEvent.setup();
    render(panel());
    const contents = screen.getByRole("textbox", { name: "Obsah" });
    await user.clear(contents);
    await user.type(contents, "moja poznámka");
    await user.selectOptions(screen.getByRole("combobox", { name: "Ikona" }), "check");

    await inLanguage("en-GB");

    expect(screen.getByRole("textbox", { name: "Contents" })).toHaveValue("moja poznámka");
    expect(screen.getByRole("combobox", { name: "Icon" })).toHaveValue("check");
    expect(screen.getByRole("option", { name: "check" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Note" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Add to page 1" })).toBeInTheDocument();
  });

  // The value of each option is the one that the file format holds.
  it("shows translated names of the line ends and adds the stored values", async () => {
    useAnnotations.setState({ mode: "line" });
    const user = userEvent.setup();
    render(panel());
    await user.selectOptions(screen.getByRole("combobox", { name: "Začiatok" }), "uzavretá šípka");
    await user.click(screen.getByRole("button", { name: "Pridať na stranu 1" }));

    expect(useAnnotations.getState().byDoc["a.pdf"]).toEqual([
      expect.objectContaining({ type: "line", style: "solid", arrow_start: "closed_arrow", arrow_end: "open_arrow" }),
    ]);
    expect(screen.getByText("Čiara / šípka (s. 1)")).toBeInTheDocument();

    await inLanguage("en-GB");

    expect(screen.getByText("Line / Arrow (p1)")).toBeInTheDocument();
  });
});

describe("an open tool option and the language", () => {
  it("rewrites the watermark labels and keeps the entered text", async () => {
    function Tool() {
      const [value, setValue] = useState(DEFAULT_WATERMARK_OPTIONS);
      return <WatermarkOptions value={value} onChange={setValue} />;
    }
    const user = userEvent.setup();
    render(<Tool />);
    const text = screen.getByRole("textbox", { name: "Text" });
    await user.clear(text);
    await user.type(text, "tajné");
    expect(screen.getByText("Rodina písma")).toBeInTheDocument();

    await inLanguage("en-GB");

    expect(screen.getByText("Font family")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Text" })).toHaveValue("tajné");
  });

  it("names the tool of a job in the chosen language", async () => {
    useJobsStore.getState().start("j1", "convert_export", ["a.pdf"]);
    useJobsStore.getState().hear({ type: "progress", job_id: "j1", ratio: 0.5 });
    render(<ProgressList tools={["convert_export"]} />);
    expect(screen.getByRole("progressbar", { name: "Priebeh: Konvertovať z PDF" })).toBeInTheDocument();

    await inLanguage("en-GB");

    expect(screen.getByRole("progressbar", { name: "Convert from PDF progress" })).toBeInTheDocument();
  });
});
