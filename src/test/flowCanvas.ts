// The canvas library reads sizes from the browser, and jsdom has no layout.
// This gives it what it reads, so a test sees nodes, handles and zoom.
import { vi } from "vitest";

export function startFlowCanvas(): void {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(private readonly report: ResizeObserverCallback) {}
      observe(target: Element) {
        this.report([{ target } as ResizeObserverEntry], this as unknown as ResizeObserver);
      }
      unobserve() {}
      disconnect() {}
    }
  );
  vi.stubGlobal(
    "DOMMatrixReadOnly",
    class {
      m22: number;
      constructor(transform: string) {
        this.m22 = Number(/scale\(([\d.]+)\)/.exec(transform)?.[1] ?? 1);
      }
    }
  );
  // A canvas and its nodes: only the canvas has no size of its own.
  const side = (own: "width" | "height", canvas: number) =>
    function (this: HTMLElement) {
      return parseFloat(this.style[own]) || canvas;
    };
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(side("width", 800));
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(side("height", 600));
}
