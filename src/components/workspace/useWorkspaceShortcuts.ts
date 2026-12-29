// Plan 060 task T1 (R1/R2): wires `commandForEvent` to real keydown events,
// once per mounted workspace (not once per panel), and dispatches into the
// zoom store / shared save and field-navigation flows. Resolution lives in
// `shortcuts.ts` so it can be unit-tested without touching the DOM.
import { useEffect } from "react";
import { useWorkspace } from "@/stores/workspaceStore";
import { historyStore } from "@/stores/historyStore";
import { canSaveAs, hasUnsavedWork } from "@/lib/unsavedWork";
import { saveDocument, toastSaveFailure, type SaveDocumentOptions } from "@/lib/documentSave";
import { commandForEvent } from "@/lib/shortcutRegistry";
import { shortcutFocus, type ShortcutAction } from "./shortcuts";
import { requestWorkspacePrint } from "./printRequest";

async function saveAndTell(docId: string, options?: SaveDocumentOptions): Promise<void> {
  toastSaveFailure(await saveDocument(docId, options), docId);
}

/** The actions that only call one handler. */
const HANDLER_OF = {
  "toggle-book-mode": "onToggleBookMode",
  "previous-page": "onPreviousPage",
  "next-page": "onNextPage",
  "previous-spread": "onPreviousSpread",
  "next-spread": "onNextSpread",
  "first-page": "onFirstPage",
  "last-page": "onLastPage",
  "open-search": "onOpenSearch",
  "open-shortcuts": "onOpenShortcuts",
} as const satisfies Partial<Record<ShortcutAction["type"], keyof WorkspaceShortcutHandlers>>;

/** False when no one listens: the key then stays with the window. */
function run(handler: (() => void) | undefined): boolean {
  handler?.();
  return handler !== undefined;
}

function runAction(
  action: ShortcutAction,
  docId: string,
  zoom: ZoomActions,
  handlers: WorkspaceShortcutHandlers,
): boolean {
  if (action.type in HANDLER_OF) return run(handlers[HANDLER_OF[action.type as keyof typeof HANDLER_OF]]);
  switch (action.type) {
    case "zoom-in":
      zoom.zoomIn(docId);
      return true;
    case "zoom-out":
      zoom.zoomOut(docId);
      return true;
    case "zoom-reset":
      zoom.resetZoom(docId);
      return true;
    case "save":
      if (hasUnsavedWork(docId)) void saveAndTell(docId);
      return true;
    case "save-as":
      if (canSaveAs(docId)) void saveAndTell(docId, { forcePrompt: true });
      return true;
    case "print":
      requestWorkspacePrint(docId);
      return true;
    case "undo":
      historyStore.getState().undo(docId);
      return true;
    case "redo":
      historyStore.getState().redo(docId);
      return true;
    case "delete-pending":
      handlers.onDeletePending?.();
      return true;
    case "next-field":
      return handlers.onNextField?.() ?? false;
    case "previous-field":
      return handlers.onPreviousField?.() ?? false;
    case "confirm-next-field":
      handlers.onConfirmNextField?.();
      return true;
    case "next-search-match":
      return handlers.searchOpen === true && run(handlers.onNextSearchMatch);
    case "previous-search-match":
      return handlers.searchOpen === true && run(handlers.onPreviousSearchMatch);
    // Escape is taken on capture; the app commands have their own handlers.
    default:
      return false;
  }
}

interface ZoomActions {
  zoomIn: (docId: string) => void;
  zoomOut: (docId: string) => void;
  resetZoom: (docId: string) => void;
}

const NO_ZOOM: ZoomActions = { zoomIn: () => {}, zoomOut: () => {}, resetZoom: () => {} };

interface WorkspaceShortcutHandlers {
  /** False when no page is on the screen that a zoom could change. */
  canZoom?: boolean;
  /** Plan 062 T1.1: Delete / Backspace on a selected pending fill. */
  onDeletePending?: () => void;
  /** False when the page has no other field to go to: Tab then goes to the next
   * control, as in every window. */
  onNextField?: () => boolean;
  onPreviousField?: () => boolean;
  onConfirmNextField?: () => void;
  onPreviousPage?: () => void;
  onNextPage?: () => void;
  onPreviousSpread?: () => void;
  onNextSpread?: () => void;
  onToggleBookMode?: () => void;
  onFirstPage?: () => void;
  onLastPage?: () => void;
  onOpenSearch?: () => void;
  onOpenShortcuts?: () => void;
  searchOpen?: boolean;
  onCloseSearch?: () => void;
  onNextSearchMatch?: () => void;
  onPreviousSearchMatch?: () => void;
}

/** Registers the workspace keyboard shortcuts for the given document.
 * Call once at the workspace level - see `Workspace.tsx`. */
export function useWorkspaceShortcuts(
  docId: string,
  handlers: WorkspaceShortcutHandlers = {},
): void {
  const zoomIn = useWorkspace((s) => s.zoomIn);
  const zoomOut = useWorkspace((s) => s.zoomOut);
  const resetZoom = useWorkspace((s) => s.resetZoom);
  const {
    canZoom = true,
    onDeletePending,
    onNextField,
    onPreviousField,
    onConfirmNextField,
    onPreviousPage,
    onNextPage,
    onPreviousSpread,
    onNextSpread,
    onToggleBookMode,
    onFirstPage,
    onLastPage,
    onOpenSearch,
    onOpenShortcuts,
    searchOpen = false,
    onCloseSearch,
    onNextSearchMatch,
    onPreviousSearchMatch,
  } = handlers;

  useEffect(() => {
    // An open search box gets Escape before the bar of a selected item and
    // before the panels. Radix closes its top layer (a dialog, a popover, a
    // menu) in the capture phase of `document` and marks the event, so this
    // listener is one step later, on the root element: one Escape then closes
    // the layer and leaves the search open.
    function onCaptureKeyDown(e: KeyboardEvent) {
      if (e.defaultPrevented) return;
      const action = commandForEvent(e, shortcutFocus(e.target));
      if (action?.type !== "close-search" || !searchOpen || !onCloseSearch) return;
      e.preventDefault();
      e.stopPropagation();
      onCloseSearch();
    }

    function onKeyDown(e: KeyboardEvent) {
      const action = commandForEvent(e, shortcutFocus(e.target));
      if (!action) return;
      const handled = runAction(action, docId, canZoom ? { zoomIn, zoomOut, resetZoom } : NO_ZOOM, {
        onDeletePending,
        onNextField,
        onPreviousField,
        onConfirmNextField,
        onPreviousPage,
        onNextPage,
        onPreviousSpread,
        onNextSpread,
        onToggleBookMode,
        onFirstPage,
        onLastPage,
        onOpenSearch,
        onOpenShortcuts,
        searchOpen,
        onCloseSearch,
        onNextSearchMatch,
        onPreviousSearchMatch,
      });
      if (handled) e.preventDefault();
    }
    const root = document.documentElement;
    root.addEventListener("keydown", onCaptureKeyDown, true);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      root.removeEventListener("keydown", onCaptureKeyDown, true);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [
    docId,
    canZoom,
    zoomIn,
    zoomOut,
    resetZoom,
    onDeletePending,
    onNextField,
    onPreviousField,
    onConfirmNextField,
    onPreviousPage,
    onNextPage,
    onPreviousSpread,
    onNextSpread,
    onToggleBookMode,
    onFirstPage,
    onLastPage,
    onOpenSearch,
    onOpenShortcuts,
    searchOpen,
    onCloseSearch,
    onNextSearchMatch,
    onPreviousSearchMatch,
  ]);
}
