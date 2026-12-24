// The text box of the annotation panel (plan 177 A4, step 4): the panel has
// the same text controls as the bar on the page, and the new item gets
// exactly what they show. The annotation store is the real one.
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import i18n from "@/i18n";
import { stubResizeObserver } from "@/test/resizeObserver";
import { systemFont } from "@/test/systemFont";
import { useAnnotations } from "@/stores/annotationsStore";

const { listFontsCmd } = vi.hoisted(() => ({ listFontsCmd: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@/hooks/useAutosave", () => ({ useAutosave: () => {} }));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);
vi.mock("@/bindings", () => ({
  commands: { listFontsCmd, missingCharactersCmd: vi.fn(async () => ({ status: "ok", data: ["ľ"] })) },
}));

import { useFontList } from "@/lib/fontList";
import { EditAnnotationsPanel } from "../EditAnnotationsPanel";

const DOC = "A:\\docs\\letter.pdf";
const button = (name: string) => screen.getByRole("button", { name });

beforeEach(async () => {
  stubResizeObserver();
  localStorage.clear();
  await i18n.changeLanguage("en-GB");
  useAnnotations.setState({ byDoc: {}, mode: "highlight" });
  useFontList.setState(useFontList.getInitialState(), true);
  listFontsCmd.mockResolvedValue({
    status: "ok",
    data: { fonts: [systemFont("Arial", { postscript_name: "ArialMT" })], hidden_families: 0 },
  });
});

afterEach(() => vi.unstubAllGlobals());

async function openTextBox() {
  render(<EditAnnotationsPanel docPath={DOC} pageWidth={600} pageHeight={800} />);
  await userEvent.click(button("Text box"));
}

const added = () => useAnnotations.getState().byDoc[DOC][0];

it("adds a text with the font, size, colour and alignment of the controls", async () => {
  await openTextBox();
  await userEvent.click(button("Font: Helvetica"));
  await userEvent.click((await screen.findAllByRole("option", { name: "Arial" }))[0]);
  await userEvent.click(button("Increase font size"));
  await userEvent.click(button("Pick Text colour"));
  await userEvent.click(button("Use #dc2626"));
  await userEvent.keyboard("{Escape}");
  await userEvent.click(button("Right"));
  await userEvent.click(button("Bottom"));
  await userEvent.click(button("Add to page 1"));

  const red = [0xdc / 255, 0x26 / 255, 0x26 / 255];
  expect(added()).toMatchObject({
    type: "free_text",
    style: {
      font_family: "Arial",
      font_postscript_name: "ArialMT",
      size_pt: 13,
      color: red,
      align: "right",
      vertical_align: "bottom",
    },
    border_color: red,
    background_fill: null,
  });
});

it("starts with black text and not with the yellow of the highlighter", async () => {
  await openTextBox();
  await userEvent.click(button("Add to page 1"));
  expect(added()).toMatchObject({ style: { color: [0, 0, 0] } });
});

it("n4_names_a_missing_character_in_the_panel", async () => {
  await openTextBox();
  await waitFor(() =>
    expect(screen.getByRole("status")).toHaveTextContent("Helvetica does not have these characters: ľ."),
  );
});
