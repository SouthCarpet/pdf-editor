// Plan 177 A3, P2: the options of an OCR step in a pipeline. A stored
// language that is gone stays in the field and is named.
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";

const { listOcrBackends } = vi.hoisted(() => ({ listOcrBackends: vi.fn() }));
vi.mock("@/bindings", () => ({ commands: { listOcrBackends } }));

import { nodeKindByKey } from "@/pipeline/nodeKinds";
import { useAppStore } from "@/stores/appStore";
import { useOcrBackendsStore } from "@/stores/ocrBackendsStore";
import { DEFAULT_OCR_OPTIONS } from "../defaults";
import { OcrOptions } from "../OcrOptions";

function installed(tesseract: string[]) {
  const engine = (id: string, supported_languages: string[]) => ({
    id,
    display_name: id,
    supported_languages,
    supports_multi_language: true,
    available: true,
  });
  listOcrBackends.mockResolvedValue([
    engine("tesseract", tesseract),
    engine("rapidocr", ["eng", "slk"]),
  ]);
}

function Panel({ language }: { language: string }) {
  const [value, setValue] = useState({ ...DEFAULT_OCR_OPTIONS, language });
  return <OcrOptions value={value} onChange={setValue} />;
}

const languageField = () => screen.getByRole("textbox", { name: "Language" });

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  useOcrBackendsStore.setState(useOcrBackendsStore.getInitialState(), true);
  useAppStore.setState({ ocrLanguage: null });
});

describe("OcrOptions language", () => {
  it("names a stored language that is not installed and does not change it", async () => {
    installed(["eng"]);
    render(<Panel language="eng+fra+ita" />);

    expect(
      await screen.findByText(
        "Not installed: fra, ita. Add them in Settings, Components, or enter another language."
      )
    ).toBeInTheDocument();
    expect(languageField()).toHaveValue("eng+fra+ita");
  });

  it("shows the languages of the files and no warning when all are there", async () => {
    installed(["eng", "fra"]);
    render(<Panel language="eng+fra" />);

    expect(await screen.findByText("fra")).toBeInTheDocument();
    expect(screen.queryByText("slk")).toBeNull();
    expect(screen.queryByText(/Not installed/)).toBeNull();
  });

  it("takes the first installed language on a change of the engine without English", async () => {
    const user = userEvent.setup();
    installed(["ces", "fra"]);
    render(<Panel language="slk" />);
    await screen.findByText("ces");
    const engine = screen.getByRole("combobox", { name: "OCR engine" });

    await user.selectOptions(engine, "rapidocr");
    expect(languageField()).toHaveValue("slk");
    await user.selectOptions(engine, "tesseract");
    expect(languageField()).toHaveValue("ces");
  });
});

describe("the last used language", () => {
  const lastUsed = () => useAppStore.getState().ocrLanguage;

  it("a choice in the step becomes the last used one", async () => {
    installed(["eng", "slk"]);
    render(<Panel language="eng" />);
    await screen.findByText("slk");

    await userEvent.clear(languageField());
    await userEvent.type(languageField(), "slk+eng");

    expect(lastUsed()).toBe("slk+eng");
  });

  it("a language that is not installed does not become the last used one", async () => {
    installed(["eng", "slk"]);
    useAppStore.setState({ ocrLanguage: "slk" });
    render(<Panel language="" />);
    await screen.findByText("eng");

    await userEvent.type(languageField(), "fra");

    expect(lastUsed()).toBe("slk");
  });

  it("a stored step keeps its language and changes nothing", async () => {
    installed(["eng", "slk"]);
    useAppStore.setState({ ocrLanguage: "slk" });
    render(<Panel language="eng" />);
    await screen.findByText("slk");

    expect(languageField()).toHaveValue("eng");
    expect(lastUsed()).toBe("slk");
  });
});

describe("a new OCR step", () => {
  const newStep = () => nodeKindByKey("ocr").defaultPayload();

  it("ocr_step_starts_with_the_last_used_language", async () => {
    installed(["eng", "slk", "ces"]);
    useAppStore.setState({ ocrLanguage: "slk+ces" });
    await useOcrBackendsStore.getState().load();

    expect(newStep()).toMatchObject({ options: { language: "slk+ces" } });
  });

  it("does not start with a last used language that is not installed any more", async () => {
    installed(["ces", "eng"]);
    useAppStore.setState({ ocrLanguage: "slk" });
    await useOcrBackendsStore.getState().load();

    expect(newStep()).toMatchObject({ options: { language: "eng" } });
  });

  it("starts with the first installed language when English is absent", async () => {
    installed(["ces", "fra"]);
    await useOcrBackendsStore.getState().load();

    expect(newStep()).toMatchObject({ options: { engine: "tesseract", language: "ces" } });
  });

  it("starts with English when it is installed", async () => {
    installed(["ces", "eng"]);
    await useOcrBackendsStore.getState().load();

    expect(newStep()).toMatchObject({ options: { language: "eng" } });
  });
});
