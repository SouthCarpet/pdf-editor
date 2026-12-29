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

function runAction(
  action: ShortcutAction,
  docId: string,
  zoom: ZoomActions,
  handlers: WorkspaceShortcutHandlers,
): boolean {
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
    case "toggle-book-mode":
      handlers.onToggleBookMode?.();
      return handlers.onToggleBookMode !== undefined;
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
    case "previous-page":
      handlers.onPreviousPage?.();
      return handlers.onPreviousPage !== undefined;
    case "next-page":
      handlers.onNextPage?.();
      return handlers.onNextPage !== undefined;
    case "previous-spread":
      handlers.onPreviousSpread?.();
      return handlers.onPreviousSpread !== undefined;
    case "next-spread":
      handlers.onNextSpread?.();
      return handlers.onNextSpread !== undefined;
    case "first-page":
      handlers.onFirstPage?.();
      return handlers.onFirstPage !== undefined;
    case "last-page":
      handlers.onLastPage?.();
      return handlers.onLastPage !== undefined;
    case "open-search":
      handlers.onOpenSearch?.();
      return handlers.onOpenSearch !== undefined;
    case "open-shortcuts":
      handlers.onOpenShortcuts?.();
      return handlers.onOpenShortcuts !== undefined;
    case "next-search-match":
      if (!handlers.searchOpen) return false;
      handlers.onNextSearchMatch?.();
      return handlers.onNextSearchMatch !== undefined;
    case "previous-search-match":
      if (!handlers.searchOpen) return false;
      handlers.onPreviousSearchMatch?.();
      return handlers.onPreviousSearchMatch !== undefined;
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
