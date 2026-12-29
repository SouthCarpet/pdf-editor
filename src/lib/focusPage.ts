/** The part of the page that had the focus is gone. The page takes it, so Tab
 * goes on from the start of the page and not from the start of the window. */
export function focusPage(): void {
  document.querySelector<HTMLElement>("main")?.focus();
}
