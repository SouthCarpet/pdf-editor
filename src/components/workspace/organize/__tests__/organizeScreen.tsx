/* eslint-disable react-refresh/only-export-components -- helpers of tests */
// A small Organize screen for tests: a grid of a given size and a document
// whose pages count their drawing.
import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import type * as pdfjs from "pdfjs-dist";
import { vi } from "vitest";
import { OrganizeView } from "../OrganizeView";

export const DOC = "A:\\docs\\order.pdf";
/** The room of the grid in a window of 1440 x 900. */
export const LARGE = { width: 1440, height: 620 };

/** jsdom has no layout, so the grid gets its size here. */
export function stubGridSize(size: { width: number; height: number }): void {
  const isGrid = (element: Element) => element.hasAttribute("data-page-grid");
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return isGrid(this) ? size.width : 0;
  });
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return isGrid(this) ? size.height : 0;
  });
}

export interface FakePdf {
  pdf: pdfjs.PDFDocumentProxy;
  /** The numbers of the pages that were drawn, from 1. */
  drawn: number[];
  /** The numbers of the pages whose drawing was stopped. */
  cancelled: number[];
}

const A4: readonly [number, number] = [595, 842];

/** `finishes: false` keeps each picture in the state "is drawn now". `sizes`
 * has the width and the height of the first pages; each other one is A4. */
export function fakePdf(
  numPages: number,
  { finishes = true, rotate = 0, sizes = [] as readonly (readonly [number, number])[] } = {},
): FakePdf {
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({} as never);
  const drawn: number[] = [];
  const cancelled: number[] = [];
  const viewportOf = (number: number, scale: number, rotation: number) => {
    const size = sizes[number - 1] ?? A4;
    const [width, height] = rotation % 180 === 0 ? size : [size[1], size[0]];
    return { width: width * scale, height: height * scale, viewBox: [0, 0, ...size], rotation };
  };
  const getPage = async (number: number) => ({
    rotate,
    getViewport: ({ scale, rotation = rotate }: { scale: number; rotation?: number }) =>
      viewportOf(number, scale, rotation),
    getAnnotations: async () => [],
    render: () => {
      drawn.push(number);
      return {
        promise: finishes ? Promise.resolve() : new Promise(() => {}),
        cancel: () => cancelled.push(number),
      };
    },
  });
  const pdf = { numPages, getPage, annotationStorage: { setValue: () => {}, remove: () => {} } };
  return { pdf: pdf as unknown as pdfjs.PDFDocumentProxy, drawn, cancelled };
}

function Screen({ pdf, first }: { pdf: pdfjs.PDFDocumentProxy; first: number }) {
  const [page, setPage] = useState(first);
  return (
    <>
      <OrganizeView pdf={pdf} docPath={DOC} activePage={page} onActivePage={setPage} />
      <output data-testid="active-page">{page + 1}</output>
      <button type="button" onClick={() => setPage(pdf.numPages - 1)}>
        last page of the workspace
      </button>
    </>
  );
}

export function showOrganize(pdf: pdfjs.PDFDocumentProxy, first = 0) {
  const view = render(<Screen pdf={pdf} first={first} />);
  return {
    ...view,
    load: (next: pdfjs.PDFDocumentProxy) => view.rerender(<Screen pdf={next} first={first} />),
  };
}

export const grid = () => screen.getByRole("listbox");
export const cards = () => screen.getAllByRole("option");
export const card = (name: string | RegExp) => screen.getByRole("option", { name });
export const cardNames = () => cards().map((item) => item.getAttribute("aria-label"));
export const selectedNames = () =>
  screen.queryAllByRole("option", { selected: true }).map((item) => item.getAttribute("aria-label"));
export const activePage = () => screen.getByTestId("active-page").textContent;
export const changes = () => screen.getByTestId("organize-changes").textContent;
/** jsdom fires no scroll event when the code moves the grid. */
export const settle = () => fireEvent.scroll(grid());
export function press(key: string, more: object = {}): void {
  fireEvent.keyDown(grid(), { key, ...more });
  settle();
}

/** Scrolls the grid as the wheel does. */
export function scrollGrid(top: number): void {
  grid().scrollTop = top;
  settle();
}

/** The card with the focus, also when it is not in the document. */
export function focusedName(): string | null {
  const id = grid().getAttribute("aria-activedescendant");
  return id === null ? null : (document.getElementById(id)?.getAttribute("aria-label") ?? null);
}
