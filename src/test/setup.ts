import "@testing-library/jest-dom/vitest";

// jsdom provides a Storage implementation but Vitest 4 sometimes does not wire
// it for the global window. Inject a minimal in-memory polyfill if missing.
if (typeof localStorage === "undefined" || typeof localStorage.setItem !== "function") {
  const store = new Map<string, string>();
  const polyfill = {
    getItem: (k: string) => (store.has(k) ? store.get(k)! : null),
    setItem: (k: string, v: string) => void store.set(k, String(v)),
    removeItem: (k: string) => void store.delete(k),
    clear: () => store.clear(),
    key: (i: number) => Array.from(store.keys())[i] ?? null,
    get length() {
      return store.size;
    },
  };
  Object.defineProperty(globalThis, "localStorage", { value: polyfill });
}

// jsdom has no scrollIntoView. The one of the browser gives a promise back
// (CSSOM View, seen in the Chromium of today), so an effect that returns it breaks the
// page when it ends.
if (typeof Element !== "undefined") {
  Element.prototype.scrollIntoView = () => Promise.resolve() as unknown as void;
}
