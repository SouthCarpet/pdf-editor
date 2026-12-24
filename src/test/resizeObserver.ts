import { vi } from "vitest";

/** Radix measures popovers and sliders with ResizeObserver. jsdom has none,
 * so this stub accepts the calls and reports nothing. */
export function stubResizeObserver(): void {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
}
