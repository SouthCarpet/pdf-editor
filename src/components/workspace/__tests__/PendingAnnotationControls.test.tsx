// The bar of a selected text item: its Slovak texts, the text field, and which
// Escape and Enter close it (plan 050 R1, plan 177 A4 N6). The keys are real
// key events that go through the real Radix layers. The controls inside have
// their own tests in `TextStyleControls.test.tsx`.
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { TextStyle } from "@/bindings";
import i18n from "@/i18n";

vi.mock("@/bindings", () => ({
  commands: {
    listFontsCmd: vi.fn(async () => ({ status: "error", error: {} })),
    missingCharactersCmd: vi.fn(async () => ({ status: "ok", data: [] })),
  },
}));

import { stubResizeObserver } from "@/test/resizeObserver";
import { PendingAnnotationControls } from "../PendingAnnotationControls";

const STYLE: TextStyle = {
  font_family: "Helvetica",
  font_postscript_name: "Helvetica",
  size_pt: 14,
  bold: false,
  italic: false,
  underline: false,
  strikethrough: false,
  color: [0, 0, 0],
  background: null,
  align: "left",
  vertical_align: "top",
  letter_spacing: 0,
  line_height_multiplier: 1.2,
};

const onChangeText = vi.fn();
const onChangeStyle = vi.fn();
const onDelete = vi.fn();
const onConfirm = vi.fn();

function openBar(text = "Peter") {
  render(
    <PendingAnnotationControls
      screenRect={{ x: 10, y: 20, width: 100, height: 24 }}
      text={text}
      style={STYLE}
      onChangeText={onChangeText}
      onChangeStyle={onChangeStyle}
      onDelete={onDelete}
      onConfirm={onConfirm}
    />,
  );
}

beforeEach(async () => {
  stubResizeObserver();
  vi.clearAllMocks();
  await i18n.changeLanguage("sk");
});

afterEach(() => vi.unstubAllGlobals());

describe("PendingAnnotationControls", () => {
  it("shows the Slovak labels and the current text", () => {
    openBar();
    expect(screen.getByRole("textbox", { name: "Text" })).toHaveValue("Peter");
    expect(screen.getByRole("textbox", { name: "Veľkosť písma" })).toHaveValue("14");
    expect(screen.getByRole("button", { name: "Písmo: Helvetica" })).toBeInTheDocument();
    expect(screen.getByText("Farba textu")).toBeInTheDocument();
  });

  it("reports the edited text", async () => {
    openBar("");
    await userEvent.type(screen.getByRole("textbox", { name: "Text" }), "X");
    expect(onChangeText).toHaveBeenCalledWith("X");
  });

  it("reports a changed style as one complete style", async () => {
    openBar();
    await userEvent.click(screen.getByRole("button", { name: "Podčiarknutie" }));
    expect(onChangeStyle).toHaveBeenCalledExactlyOnceWith({ ...STYLE, underline: true });
  });

  it("removes the item with Odstrániť and closes with Potvrdiť", async () => {
    openBar();
    await userEvent.click(screen.getByRole("button", { name: "Odstrániť" }));
    expect(onDelete).toHaveBeenCalledOnce();
    await userEvent.click(screen.getByRole("button", { name: "Potvrdiť" }));
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  it("closes with Enter in the text field", async () => {
    openBar();
    await userEvent.type(screen.getByRole("textbox", { name: "Text" }), "{Enter}");
    expect(onConfirm).toHaveBeenCalledOnce();
  });
});

describe("n6 Escape and Enter", () => {
  it("n6_escape_with_no_open_list_closes_the_bar", async () => {
    openBar();
    await userEvent.keyboard("{Escape}");
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  it.each([
    ["the font list", "Písmo: Helvetica", "listbox"],
    ["the list of sizes", "Vybrať veľkosť písma", "listbox"],
    ["the colour wheel", "Vybrať farbu: Farba textu", "slider"],
  ])("n6_escape_in_%s_closes_only_that_list", async (_list, opener, role) => {
    openBar();
    await userEvent.click(screen.getByRole("button", { name: opener }));
    expect((await screen.findAllByRole(role))[0]).toBeInTheDocument();

    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole(role)).toBeNull());
    expect(onConfirm).not.toHaveBeenCalled();

    await userEvent.keyboard("{Escape}");
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  it("n6_enter_in_the_size_field_sets_the_size_and_leaves_the_bar_open", async () => {
    openBar();
    const size = screen.getByRole("textbox", { name: "Veľkosť písma" });
    await userEvent.clear(size);
    await userEvent.type(size, "20{Enter}");
    expect(onChangeStyle).toHaveBeenCalledExactlyOnceWith({ ...STYLE, size_pt: 20 });
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("takes back a typed size first and closes with the next Escape", async () => {
    openBar();
    const size = screen.getByRole("textbox", { name: "Veľkosť písma" });
    await userEvent.clear(size);
    await userEvent.type(size, "20{Escape}");
    expect(size).toHaveValue("14");
    expect(onConfirm).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    expect(onConfirm).toHaveBeenCalledOnce();
  });
});

// jsdom has no layout, so the test gives the sizes that a browser measures.
describe("the place of the bar", () => {
  afterEach(() => vi.restoreAllMocks());

  it("stays inside the viewer for an item at its bottom right corner", async () => {
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(380);
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(200);
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      return this.tagName === "MAIN" ? new DOMRect(200, 100, 400, 500) : new DOMRect(-100, -300, 800, 1100);
    });
    // The workspace puts the focus in the bar in its own layout step, so the
    // bar must have its place by then, or the browser scrolls the page.
    let placeAtFocus = "";
    function Workspace({ children }: { children: ReactNode }) {
      const host = useRef<HTMLDivElement>(null);
      useLayoutEffect(() => {
        placeAtFocus = host.current!.querySelector<HTMLElement>('[role="group"]')!.style.left;
      }, []);
      return <div ref={host}>{children}</div>;
    }
    render(
      <main>
        <Workspace>
          <PendingAnnotationControls
            screenRect={{ x: 650, y: 860, width: 40, height: 20 }}
            text="Peter"
            style={STYLE}
            onChangeText={onChangeText}
            onChangeStyle={onChangeStyle}
            onDelete={onDelete}
            onConfirm={onConfirm}
          />
        </Workspace>
      </main>,
    );
    expect(placeAtFocus).toBe("312px");
    // The viewer shows the page from 300 to 700 and from 400 to 900.
    const bar = screen.getByRole("group", { name: "Úprava vloženého textu" });
    expect(bar.style).toMatchObject({ left: "312px", top: "654px", maxWidth: "384px" });
  });
});
