// Tool picker + document-level actions top bar - placed at the top of the
// Workspace. Two groups share the row:
//   - the workspace tools (Edit / Organize / Crop / Extract / OCR /
//     Compare) - form-style tools (Merge, Split, Compress, ...) live in
//     their own routes under /tools and don't belong here.
//   - plan 060 task T1 (R2/R3): global Save / Save as for the active
//     document, a shortcut into the Convert tool, an overflow for the
//     other document-level tools, and the zoom indicator (R1).
import { useEffect, useState } from "react";
import { useStore } from "zustand";
import { Link, useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { BookOpen, Check, ChevronDown, Minus, Plus, Redo2, Search, Undo2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ToastAction, toast } from "@/components/ui/toast";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useWorkspace, ZOOM_DEFAULT, type WorkspaceTool } from "@/stores/workspaceStore";
import { useCanSaveAs, useHasUnsavedWork } from "@/lib/unsavedWork";
import { saveDocument, toastSaveFailure, type SaveDocumentOptions } from "@/lib/documentSave";
import { EMPTY_DOCUMENT_HISTORY, historyStore } from "@/stores/historyStore";
import { useDocuments } from "@/stores/documentStore";
import { fileOnDisk } from "@/lib/documentFiles";
import { useShowInFolder } from "@/components/opening/useShowInFolder";
import { useKeyText } from "@/lib/shortcutRegistry";
import { parsePageInput } from "./pageNavigation";
import { PrintDialog } from "./PrintDialog";
import { SendDialog } from "./SendDialog";
import { SignDialog } from "./SignDialog";
import {
  WORKSPACE_PRINT_REQUEST_EVENT,
  type WorkspacePrintRequestDetail,
} from "./printRequest";

const TOOLS: WorkspaceTool[] = ["edit", "organize", "crop", "extract", "ocr", "compare"];

// Document-level tools that live at their own route, not a workspace tab.
// Convert gets its own button (named in the brief); the rest sit in the
// overflow so the row stays readable.
const OVERFLOW_TOOLS = [
  { key: "compress", to: "/tools/compress" },
  { key: "merge", to: "/tools/merge" },
  { key: "split", to: "/tools/split" },
  { key: "optimize", to: "/tools/optimize" },
  { key: "unlock", to: "/tools/unlock" },
] as const;

function historyEntryText(t: ReturnType<typeof useTranslation>["t"], label: string): string {
  switch (label) {
    case "add":
      return t("workspace:history.entries.add");
    case "text":
      return t("workspace:history.entries.text");
    case "style":
      return t("workspace:history.entries.style");
    case "move":
      return t("workspace:history.entries.move");
    case "resize":
      return t("workspace:history.entries.resize");
    case "delete":
      return t("workspace:history.entries.delete");
    case "edit":
      return t("workspace:history.entries.edit");
    case "organize":
      return t("workspace:history.entries.organize");
    case "crop":
      return t("workspace:history.entries.crop");
    case "watermark":
      return t("workspace:history.entries.watermark");
    default:
      return label;
  }
}

function historyTitle(t: ReturnType<typeof useTranslation>["t"], action: "undo" | "redo", entry?: { label: string }) {
  if (!entry) return action === "undo" ? t("workspace:history.undo") : t("workspace:history.redo");
  const label = historyEntryText(t, entry.label);
  return action === "undo"
    ? t("workspace:history.undo_with_label", { label })
    : t("workspace:history.redo_with_label", { label });
}

interface Props {
  /** Absolute path of the document currently open in the workspace. */
  path: string;
  pageCount?: number;
  activePage?: number;
  onSelectPage?: (pageIndex: number) => void;
  onOpenSearch?: () => void;
  onOpenShortcuts?: () => void;
}

interface PageBoxProps {
  activePage: number;
  pageCount: number;
  onSelectPage: (pageIndex: number) => void;
}

function PageBox({ activePage, pageCount, onSelectPage }: PageBoxProps) {
  const { t } = useTranslation("workspace");
  const [draft, setDraft] = useState(String(activePage + 1));

  function commit() {
    const page = parsePageInput(draft, pageCount);
    if (page === null) {
      setDraft(String(activePage + 1));
      return;
    }
    setDraft(String(page));
    onSelectPage(page - 1);
  }

  return (
    <div className="mr-2 flex h-[var(--control-h)] items-center rounded-md border border-[var(--color-border)] bg-[var(--color-surface-raised)] px-2 text-xs tabular-nums text-[var(--color-text-muted)]">
      <input
        type="text"
        inputMode="numeric"
        value={draft}
        aria-label={t("navigation.page_input")}
        disabled={pageCount < 1}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
        }}
        className="w-8 bg-transparent text-right tabular-nums text-[var(--color-text)] focus-visible:outline-none"
      />
      <span aria-hidden="true" className="px-1">/</span>
      <span>{pageCount}</span>
    </div>
  );
}

export function WorkspaceTopBar({
  path,
  pageCount: pageCountProp,
  activePage: activePageProp,
  onSelectPage,
  onOpenSearch,
  onOpenShortcuts,
}: Props) {
  const shortcutsKey = useKeyText()("open-shortcuts");
  const { t } = useTranslation("common");
  const navigate = useNavigate();
  const tool = useWorkspace((s) => s.activeTool);
  const setTool = useWorkspace((s) => s.setTool);
  const zoom = useWorkspace((s) => s.zoomByDoc[path] ?? ZOOM_DEFAULT);
  const zoomIn = useWorkspace((s) => s.zoomIn);
  const zoomOut = useWorkspace((s) => s.zoomOut);
  const resetZoom = useWorkspace((s) => s.resetZoom);
  const zoomMode = useWorkspace((s) => s.zoomModeByDoc[path] ?? "custom");
  const setZoomMode = useWorkspace((s) => s.setZoomMode);
  const bookMode = useWorkspace((s) => s.bookModeByDoc[path] ?? false);
  const setBookMode = useWorkspace((s) => s.setBookMode);
  const storedActivePage = useWorkspace((s) => s.activePage);
  const setStoredActivePage = useWorkspace((s) => s.setActivePage);
  const storedPageCount = useDocuments((s) => s.documents.get(path)?.pageCount ?? 0);
  const hasDocument = useDocuments((s) => path.length > 0 && s.documents.has(path));
  // Plan 177 A1, fix round 1, finding 4: Convert opens with the saved file.
  const convertFile = useDocuments((s) => s.documents.get(path)?.savedPath ?? path);
  const activePage = activePageProp ?? storedActivePage;
  const pageCount = pageCountProp ?? storedPageCount;
  const canSave = useHasUnsavedWork(path);
  const canSaveAs = useCanSaveAs(path);
  const history = useStore(historyStore, (state) => state.byDoc[path] ?? EMPTY_DOCUMENT_HISTORY);
  const undoEntry = history.undo.at(-1);
  const redoEntry = history.redo.at(-1);
  // Organize shows no page that a zoom or Book view could change.
  const hasPageView = tool !== "organize";
  const [busy, setBusy] = useState(false);
  const [hint, setHint] = useState(false);
  const showInFolder = useShowInFolder();
  const [printOpen, setPrintOpen] = useState(false);
  const [sendOpen, setSendOpen] = useState(false);
  const [signOpen, setSignOpen] = useState(false);
  const [printHint, setPrintHint] = useState(false);
  const toolLabels: Record<WorkspaceTool, string> = {
    edit: t("common:tools.edit"),
    organize: t("common:tools.organize"),
    crop: t("common:tools.crop"),
    extract: t("common:tools.extract"),
    ocr: t("common:tools.ocr"),
    compare: t("common:tools.compare"),
  };
  const undoTitle = historyTitle(t, "undo", undoEntry);
  const redoTitle = historyTitle(t, "redo", redoEntry);

  async function runSave(options: SaveDocumentOptions) {
    setBusy(true);
    setHint(false);
    try {
      const result = await saveDocument(path, options);
      if (result.outcome === "nothing-to-save") setHint(true);
      if (result.outcome === "saved") showSavedToast();
      toastSaveFailure(result, path);
    } finally {
      setBusy(false);
    }
  }

  function onSave() {
    return runSave({});
  }

  function onSaveAs() {
    return runSave({ forcePrompt: true });
  }

  function showSavedToast() {
    const savedPath = fileOnDisk(path);
    toast({
      title: t("workspace:save_toast.saved"),
      action: (
        <ToastAction altText={t("common:show_in_folder")} onClick={() => void showInFolder([savedPath])}>
          {t("common:show_in_folder")}
        </ToastAction>
      ),
    });
  }

  function selectTool(nextTool: WorkspaceTool) {
    setTool(nextTool);
    if (nextTool !== "compare") return;
    void navigate({
      to: "/workspace/$docId",
      params: { docId: encodeURIComponent(path) },
      search: { tool: "compare" },
    });
  }

  useEffect(() => {
    function onPrintRequest(event: Event) {
      const { docId } = (event as CustomEvent<WorkspacePrintRequestDetail>).detail;
      if (docId !== path) return;
      if (!hasDocument) {
        setPrintHint(true);
        return;
      }
      setPrintHint(false);
      setPrintOpen(true);
    }
    window.addEventListener(WORKSPACE_PRINT_REQUEST_EVENT, onPrintRequest);
    return () => window.removeEventListener(WORKSPACE_PRINT_REQUEST_EVENT, onPrintRequest);
  }, [hasDocument, path]);

  return renderToolbar();

  function renderToolbar() {
    return (
      <div className="flex flex-wrap items-center gap-1 border-b border-[var(--color-border)] bg-[var(--color-background)] px-2 py-1 text-[length:var(--text-sm)] text-[var(--color-text-muted)] [&_button]:font-normal [&_button]:text-[var(--color-text-muted)]">
        {TOOLS.map((id) => (
          <Button
            key={id}
            variant="ghost"
            aria-pressed={id === tool}
            className="text-[var(--color-text-muted)] aria-pressed:bg-[var(--color-surface-selected)]"

            onClick={() => selectTool(id)}
          >
            {toolLabels[id]}
          </Button>
        ))}

        <div aria-hidden="true" className="mx-1 h-6 w-px bg-[var(--color-border)]" />

        <Button
          variant="ghost"
          className="h-[var(--control-h)]"
          title={undoTitle}
          disabled={undoEntry === undefined}
          onClick={() => historyStore.getState().undo(path)}
        >
          <Undo2 className="mr-1 size-4" aria-hidden="true" />
          {t("workspace:history.undo")}
        </Button>
        <Button
          variant="ghost"
          className="h-[var(--control-h)]"
          title={redoTitle}
          disabled={redoEntry === undefined}
          onClick={() => historyStore.getState().redo(path)}
        >
          <Redo2 className="mr-1 size-4" aria-hidden="true" />
          {t("workspace:history.redo")}
        </Button>

        <Button variant="ghost" disabled={!canSave || busy} onClick={() => void onSave()}>
          {t("save")}
        </Button>
        <Button variant="ghost" disabled={!canSaveAs || busy} onClick={() => void onSaveAs()}>
          {t("save_as")}
        </Button>
        <Button
          variant="ghost"
          disabled={!hasDocument || busy}
          onClick={() => {
            setPrintHint(false);
            setPrintOpen(true);
          }}
        >
          {t("workspace:print.action")}
        </Button>
        <PrintDialog
          open={printOpen}
          path={path}
          pageCount={pageCount}
          disabled={!hasDocument}
          onOpenChange={setPrintOpen}
        />
        <SendDialog open={sendOpen} docId={path} onOpenChange={setSendOpen} />
        <SignDialog open={signOpen} docId={path} onOpenChange={setSignOpen} />
        {renderNotices()}

        <Link
          to="/tools/convert"
          search={{ direction: "export", file: convertFile }}
          className="inline-flex h-8 items-center justify-center rounded-md px-3 text-sm font-normal text-[var(--color-text-muted)] transition-colors hover:bg-[var(--color-surface-hover)]"
        >
          {t("workspace:toolbar.convert")}
        </Link>

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost">
              {t("workspace:toolbar.more_tools")}
              <ChevronDown className="ml-1 size-3.5" aria-hidden="true" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
            <DropdownMenuItem disabled={!hasDocument || busy} onSelect={() => setSendOpen(true)}>
              {t("workspace:send.action")}
            </DropdownMenuItem>
            <DropdownMenuItem disabled={!hasDocument || busy} onSelect={() => setSignOpen(true)}>
              {t("workspace:sign.action")}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            {OVERFLOW_TOOLS.map(({ key, to }) => (
              <DropdownMenuItem key={key} asChild>
                {/* `to` iterates a plain string array; see `ToolTile.tsx`
                  for the same cast against the generated route union. */}
                <Link to={to as never}>{t(`tools.${key}`)}</Link>
              </DropdownMenuItem>
            ))}
            <DropdownMenuSeparator />
            <DropdownMenuItem onSelect={onOpenShortcuts}>
              {t("workspace:shortcuts.open_shortcuts")}{" "}
              <DropdownMenuShortcut>{shortcutsKey}</DropdownMenuShortcut>
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>

        <div className="ml-auto flex items-center gap-1">
          {onOpenSearch && (
            <Button
              type="button"

              variant="ghost"
              className="h-[var(--control-h)] w-[var(--control-h)] p-0 transition-transform"
              aria-label={t("workspace:search.open")}
              onClick={onOpenSearch}
            >
              <Search className="size-4" aria-hidden="true" />
            </Button>
          )}
          <PageBox
            key={activePage}
            activePage={activePage}
            pageCount={pageCount}
            onSelectPage={onSelectPage ?? setStoredActivePage}
          />
          <Button
            type="button"

            variant="ghost"
            className={bookMode ? "h-[var(--control-h)] w-[var(--control-h)] bg-[var(--color-accent-soft)] p-0" : "h-[var(--control-h)] w-[var(--control-h)] p-0"}
            aria-label={t("workspace:toolbar.book_mode")}
            aria-pressed={bookMode}
            title={t("workspace:toolbar.book_mode")}
            disabled={pageCount <= 1 || !hasPageView}
            onClick={() => setBookMode(path, !bookMode)}
          >
            <BookOpen className="size-4" aria-hidden="true" />
          </Button>
          <Button
            variant="ghost"
            className="w-8 px-0"
            aria-label={t("workspace:zoom_out")}
            disabled={!hasPageView}
            onClick={() => zoomOut(path)}
          >
            <Minus className="size-4" aria-hidden="true" />
          </Button>
          <button
            type="button"
            className="min-w-12 rounded-md px-1 text-center text-xs tabular-nums text-[var(--color-text-muted)] transition-colors enabled:hover:text-[var(--color-text)] disabled:text-[var(--color-disabled-text)]"
            title={t("workspace:toolbar.zoom_reset")}
            disabled={!hasPageView}
            onClick={() => resetZoom(path)}
          >
            {Math.round(zoom * 100)}%
          </button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                type="button"

                variant="ghost"
                className="h-[var(--control-h)] w-8 p-0"
                aria-label={t("workspace:toolbar.zoom_modes")}
                disabled={!hasPageView}
              >
                <ChevronDown className="size-3.5" aria-hidden="true" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onSelect={() => setZoomMode(path, "fit-width")}>
                <Check
                  className={zoomMode === "fit-width" ? "mr-2 size-4" : "mr-2 size-4 opacity-0"}
                  aria-hidden="true"
                />
                {t("workspace:toolbar.fit_width")}
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => setZoomMode(path, "fit-page")}>
                <Check
                  className={zoomMode === "fit-page" ? "mr-2 size-4" : "mr-2 size-4 opacity-0"}
                  aria-hidden="true"
                />
                {t("workspace:toolbar.fit_page")}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <Button
            variant="ghost"
            className="w-8 px-0"
            aria-label={t("workspace:zoom_in")}
            disabled={!hasPageView}
            onClick={() => zoomIn(path)}
          >
            <Plus className="size-4" aria-hidden="true" />
          </Button>
        </div>
      </div>
    );
  }
  function renderNotices() {
    return <>
      {hint && (
        <span role="status" className="text-xs text-[var(--color-text-muted)]">
          {t("workspace:close_guard.text_draft_hint")}
        </span>
      )}
      {printHint && (
        <span role="status" className="text-xs text-[var(--color-text-muted)]">
          {t("workspace:print.no_document")}
        </span>
      )}
    </>;
  }

}
