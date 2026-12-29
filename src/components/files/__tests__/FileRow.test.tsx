// Plan 177 A6, controller call 13: what a row of a file shows.
import { render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import "@/i18n";
import { FileRow } from "../FileRow";

it("shows the start and the end of a name with 200 letters", () => {
  const name = `${"Zmluva ".repeat(28)}v2.pdf`;
  const path = `C:\\Zmluvy\\${name}`;
  render(<FileRow path={path} folder="C:\Zmluvy" onRemove={vi.fn()} />);

  const row = screen.getByTitle(path);
  const [start, end] = row.querySelectorAll("[aria-hidden] > span");
  expect(start).toHaveClass("overflow-hidden", "text-ellipsis");
  expect(end).toHaveTextContent("v2.pdf");
  expect(end).toHaveClass("shrink-0");
  expect(`${start.textContent}${end.textContent}`).toBe(name);
  expect(screen.getByText(`${name}, C:\\Zmluvy`)).toBeInTheDocument();
});
