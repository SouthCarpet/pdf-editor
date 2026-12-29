// Plan 177 A6 call 21: a save loads the file again. With scans of 300 dpi the
// page was white for more than 8 seconds after it, because the canvas was
// emptied at the start and the strip asked the one worker of pdf.js first.
import { beforeEach, expect, it, vi } from "vitest";
import { act, render } from "@testing-library/react";
import type * as pdfjs from "pdfjs-dist";
import { PdfViewer } from "../PdfViewer";

/** What each canvas shows. As in a browser, a new width empties the canvas. */
const shown = new Map<HTMLCanvasElement, string>();
const width = Object.getOwnPropertyDescriptor(HTMLCanvasElement.prototype, "width")!;

beforeEach(() => {
  shown.clear();
  Object.defineProperty(HTMLCanvasElement.prototype, "width", {
    configurable: true,
    get: width.get,
    set(this: HTMLCanvasElement, value: number) {
      shown.delete(this);
      width.set!.call(this, value);
    },
  });
  HTMLCanvasElement.prototype.getContext = vi.fn(function (this: HTMLCanvasElement) {
    return { drawImage: (from: HTMLCanvasElement) => shown.set(this, shown.get(from) ?? "nothing") };
  }) as never;
  return () => Object.defineProperty(HTMLCanvasElement.prototype, "width", width);
});

/** A file whose pages are drawn when the test says so. */
function slowFile(name: string, pageWidth = 595) {
  const started: number[] = [];
  const finish = new Map<number, () => void>();
  const pdf = {
    annotationStorage: { setValue: () => {}, remove: () => {} },
    getPage: async (page: number) => ({
      getViewport: ({ scale }: { scale: number }) => ({ width: pageWidth * scale, height: 842 * scale }),
      render: ({ canvas }: { canvas: HTMLCanvasElement }) => {
        started.push(page);
        let cancel = () => {};
        const promise = new Promise<void>((resolve, reject) => {
          finish.set(page, () => {
            shown.set(canvas, `${name}, page ${page}`);
            resolve();
          });
          cancel = () => reject(Object.assign(new Error("stopped"), { name: "RenderingCancelledException" }));
        });
        return { promise, cancel: () => cancel() };
      },
    }),
  } as unknown as pdfjs.PDFDocumentProxy;
  return { pdf, started, finish: (page: number) => act(async () => finish.get(page)!()) };
}

const settle = () => act(async () => {});
const BOX = { width: 100, height: 100 };

async function openPage3() {
  const before = slowFile("before");
  const view = render(<PdfViewer pdf={before.pdf} pageIndex={2} zoom={1} />);
  await settle();
  await before.finish(3);
  const canvas = view.container.querySelector("canvas")!;
  expect(shown.get(canvas)).toBe("before, page 3");
  return { view, canvas };
}

it("keeps the picture of the page after a save until the new one is drawn", async () => {
  const { view, canvas } = await openPage3();
  const after = slowFile("after");

  view.rerender(<PdfViewer pdf={after.pdf} pageIndex={2} zoom={1} />);
  await settle();
  expect(after.started).toEqual([3]);
  expect(shown.get(canvas)).toBe("before, page 3");

  await after.finish(3);
  expect(shown.get(canvas)).toBe("after, page 3");
});

it("does not keep the picture of another page or of a page with another size", async () => {
  const { view, canvas } = await openPage3();

  view.rerender(<PdfViewer pdf={slowFile("after").pdf} pageIndex={3} zoom={1} />);
  await settle();
  expect(shown.get(canvas)).toBeUndefined();

  const second = await openPage3();
  second.view.rerender(<PdfViewer pdf={slowFile("after", 842).pdf} pageIndex={2} zoom={1} />);
  await settle();
  expect(shown.get(second.canvas)).toBeUndefined();
});

it("does not keep a small picture, because its card can now stand for another page", async () => {
  const before = slowFile("before");
  const view = render(<PdfViewer pdf={before.pdf} pageIndex={2} zoom={1} fitBox={BOX} />);
  await settle();
  await before.finish(3);

  view.rerender(<PdfViewer pdf={slowFile("after").pdf} pageIndex={2} zoom={1} fitBox={BOX} />);
  await settle();
  expect(shown.get(view.container.querySelector("canvas")!)).toBeUndefined();
});

it("draws the big page before the small pictures of the same file", async () => {
  const file = slowFile("scans");
  const view = (page: number | null) => (
    <>
      <PdfViewer pdf={file.pdf} pageIndex={0} zoom={1} fitBox={BOX} />
      {page !== null && <PdfViewer pdf={file.pdf} pageIndex={page} zoom={1} />}
    </>
  );
  render(view(9));
  await settle();
  expect(file.started).toEqual([10]);

  await file.finish(10);
  expect(file.started).toEqual([10, 1]);
});

it("draws the small pictures also when the big page goes away before it is drawn", async () => {
  const file = slowFile("scans");
  const small = <PdfViewer pdf={file.pdf} pageIndex={0} zoom={1} fitBox={BOX} />;
  render(small);
  const big = render(<PdfViewer pdf={file.pdf} pageIndex={9} zoom={1} />);
  await settle();
  expect(file.started).toEqual([10]);

  big.unmount();
  await settle();
  expect(file.started).toEqual([10, 1]);
});
