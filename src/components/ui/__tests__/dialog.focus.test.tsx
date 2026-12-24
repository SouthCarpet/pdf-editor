// Plan 177 A3, fix round 1, F1: a modal dialog that opens with no trigger
// gives the focus back when it closes. Oracle: the case list of the class of
// F1 in the fix note.
import { useEffect, useRef, useState } from "react";
import { describe, expect, it } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Dialog, DialogContent, DialogTitle } from "../dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "../dropdown-menu";

/** The return of the focus runs in a timer after the dialog is gone. */
const afterClose = () => act(() => new Promise<void>((done) => setTimeout(done, 10)));

function Question({
  title = "Question",
  open,
  onClose,
  children,
  ...props
}: {
  title?: string;
  open: boolean;
  onClose: () => void;
  children?: React.ReactNode;
  onCloseAutoFocus?: (event: Event) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent closeLabel="Close" aria-describedby={undefined} {...props}>
        <DialogTitle>{title}</DialogTitle>
        {children}
      </DialogContent>
    </Dialog>
  );
}

/** The opener of the dialog goes away or gets disabled by the answer. */
function AnswerThatRemovesTheOpener({ how }: { how: "gone" | "disabled" }) {
  const [open, setOpen] = useState(false);
  const [answered, setAnswered] = useState(false);
  return (
    <main tabIndex={-1}>
      {answered && how === "gone" ? null : (
        <button disabled={answered} onClick={() => setOpen(true)}>
          Ask
        </button>
      )}
      <Question open={open} onClose={() => setOpen(false)}>
        <button
          onClick={() => {
            setAnswered(true);
            setOpen(false);
          }}
        >
          Yes
        </button>
      </Question>
    </main>
  );
}

/** A screen that takes the focus when it shows, after the dialog is gone. */
function NewScreen() {
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const timer = setTimeout(() => field.current?.focus());
    return () => clearTimeout(timer);
  }, []);
  return <input ref={field} aria-label="New screen" />;
}

function NextStep() {
  const [first, setFirst] = useState(false);
  const [second, setSecond] = useState(false);
  const [screenTookIt, setScreenTookIt] = useState(false);
  return (
    <main tabIndex={-1}>
      <button onClick={() => setFirst(true)}>Ask</button>
      {screenTookIt ? <NewScreen /> : null}
      <Question open={first} onClose={() => setFirst(false)}>
        <button
          onClick={() => {
            setFirst(false);
            setSecond(true);
          }}
        >
          Second question
        </button>
        <button
          onClick={() => {
            setFirst(false);
            setScreenTookIt(true);
          }}
        >
          Other screen
        </button>
      </Question>
      <Question title="Second" open={second} onClose={() => setSecond(false)} />
    </main>
  );
}

function FromMenu() {
  const [open, setOpen] = useState(false);
  return (
    <main tabIndex={-1}>
      <DropdownMenu>
        <DropdownMenuTrigger>More</DropdownMenuTrigger>
        <DropdownMenuContent>
          <DropdownMenuItem onSelect={() => setOpen(true)}>Show keys</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <Question open={open} onClose={() => setOpen(false)} />
    </main>
  );
}

function FromTextField({ onCloseAutoFocus }: { onCloseAutoFocus?: (event: Event) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <main tabIndex={-1}>
      <input
        aria-label="Note"
        defaultValue="hello world"
        onKeyDown={(event) => event.key === "F1" && setOpen(true)}
      />
      <button>Elsewhere</button>
      <Question open={open} onClose={() => setOpen(false)} onCloseAutoFocus={onCloseAutoFocus} />
    </main>
  );
}

async function askAndAnswer(how: "gone" | "disabled") {
  const user = userEvent.setup();
  render(<AnswerThatRemovesTheOpener how={how} />);
  screen.getByRole("button", { name: "Ask" }).focus();
  await user.keyboard("{Enter}");
  await user.click(screen.getByRole("button", { name: "Yes" }));
}

describe("the focus after a dialog with no trigger", () => {
  it.each(["gone", "disabled"] as const)(
    "goes to the main region when the opener is %s",
    async (how) => {
      await askAndAnswer(how);
      await waitFor(() => expect(screen.getByRole("main")).toHaveFocus());
    },
  );

  it("stays where a new screen put it", async () => {
    const user = userEvent.setup();
    render(<NextStep />);
    screen.getByRole("button", { name: "Ask" }).focus();
    await user.keyboard("{Enter}");

    await user.click(screen.getByRole("button", { name: "Other screen" }));
    await afterClose();

    expect(screen.getByRole("textbox", { name: "New screen" })).toHaveFocus();
  });

  it("stays in a second dialog, and goes to the main region when that one closes", async () => {
    const user = userEvent.setup();
    render(<NextStep />);
    const opener = screen.getByRole("button", { name: "Ask" });
    opener.focus();
    await user.keyboard("{Enter}");
    let returnsToOpener = 0;
    opener.addEventListener("focus", () => returnsToOpener++);

    await user.click(screen.getByRole("button", { name: "Second question" }));
    await afterClose();

    expect(screen.getByRole("dialog", { name: "Second" })).toContainElement(
      document.activeElement as HTMLElement,
    );
    expect(returnsToOpener).toBe(0);
    // Its own opener was in the first dialog, which is gone.
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.getByRole("main", { hidden: true })).toHaveFocus());
  });

  it("goes to the menu button when a menu item opened the dialog", async () => {
    const user = userEvent.setup();
    render(<FromMenu />);
    const menuButton = screen.getByRole("button", { name: "More" });
    menuButton.focus();
    await user.keyboard("{Enter}");
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("dialog")).toBeInTheDocument();

    await user.keyboard("{Escape}");

    await waitFor(() => expect(menuButton).toHaveFocus());
  });

  it("goes back to the text field, with its text and caret", async () => {
    const user = userEvent.setup();
    render(<FromTextField />);
    const field = screen.getByRole("textbox", { name: "Note" }) as HTMLInputElement;
    field.focus();
    field.setSelectionRange(5, 5);
    await user.keyboard("{F1}");

    await user.keyboard("{Escape}");

    await waitFor(() => expect(field).toHaveFocus());
    expect([field.value, field.selectionStart, field.selectionEnd]).toEqual(["hello world", 5, 5]);
  });

  it("leaves the target to a caller that prevents the default", async () => {
    const user = userEvent.setup();
    render(
      <FromTextField
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          screen.getByRole("button", { name: "Elsewhere" }).focus();
        }}
      />,
    );
    screen.getByRole("textbox", { name: "Note" }).focus();
    await user.keyboard("{F1}");

    await user.keyboard("{Escape}");
    await afterClose();

    expect(screen.getByRole("button", { name: "Elsewhere" })).toHaveFocus();
  });
});
