// Route-component for /workspace/$docId. Lives separately from the
// TanStack `Route = createFileRoute(...)` definition so the route file
// only exports the `Route` object (keeps React Refresh / Fast Refresh
// happy: the warning fires when a route file mixes route exports with
// any other component).
//
// Phase 11 Task 62 / 65: read the optional `?tool=` search param so the
// dashboard can land directly on a specific workspace tool. `tool=compare`
// is special-cased into a two-document workspace (no single-doc state).
import { useEffect, useState } from "react";
import { useNavigate, useParams, useSearch } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { fileOnDisk } from "@/lib/documentFiles";
import { fileToShow } from "@/lib/fileNews";
import { saveErrorText } from "@/lib/saveError";
import { Button } from "@/components/ui/button";
import { decodeDocId } from "@/lib/docId";
import { useDocumentOcr } from "@/hooks/useDocumentOcr";
import { usePageIsImage } from "@/hooks/usePageIsImage";
import { usePdfDocument } from "@/hooks/usePdfDocument";
import { useAppStore } from "@/stores/appStore";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { pickPaths } from "@/tauri/bridge";
import { ScanDetectedDialog } from "@/components/ScanDetectedDialog";
import { CompareViewer } from "./CompareViewer";
import { ComparePanel, type CompareOutcome } from "./tools/ComparePanel";
import { DocumentAutosave } from "./DocumentAutosave";
import { FileNewsNotice } from "./FileNewsNotice";
import { OcrCard } from "./OcrCard";
import { Workspace } from "./Workspace";

// AppError serialises as `{ key, data }` (see src-tauri/src/error.rs), and the
// commands throw that object directly. It is NOT an Error, so it has no
// `.message`: `String(err?.message ?? err)` fell through to `String(object)` and
// rendered the literal text "[object Object]" to the user. The key was there the
// whole time, and every key already has a translation in errors.json.
type AppErrorShape = { key: string; data?: Record<string, unknown> };

function isAppError(e: unknown): e is AppErrorShape {
  return typeof e === "object" && e !== null && typeof (e as AppErrorShape).key === "string";
}

function useWorkspaceSearch() {
  return useSearch({ from: "/workspace/$docId" });
}
type WorkspaceSearch = ReturnType<typeof useWorkspaceSearch>;

type OpenError = { key: string | null; data: Record<string, unknown>; raw?: string };

function toOpenError(err: unknown): OpenError {
  if (isAppError(err)) return { key: err.key, data: err.data ?? {} };
  const raw =
    err instanceof Error ? err.message : typeof err === "string" ? err : JSON.stringify(err);
  return { key: null, data: {}, raw };
}

export function WorkspaceRoute() {
  const { t } = useTranslation("common");
  const { docId } = useParams({ from: "/workspace/$docId" });
  const search = useWorkspaceSearch();
  const setTool = useWorkspace((s) => s.setTool);
  const isCompareMode = search.tool === "compare";
  const { path, error } = useDocumentLoader(docId, search, isCompareMode);

  // Apply the tool search param exactly once on first mount.
  useEffect(() => {
    if (search.tool) setTool(search.tool);
  }, [search.tool, setTool]);

  // Phase 17 Task 87 - persist last-session slot on doc open + on
  // unmount. v1 single-slot (slot=0); multi-tab is follow-up.
  useEffect(() => {
    if (!path) return;
    const tool = search.tool ?? "edit";
    commands
      .sessionSave({
        slot: 0,
        doc_path: path,
        tool,
        scroll_y: 0,
        zoom: 1.0,
      })
      .catch(() => { });
    return () => {
      // On unmount keep the slot (so a relaunch restores it). The
      // "Discard" button in SessionRestorePrompt clears explicitly.
    };
  }, [path, search.tool]);

  // Plan 119 p1: after a save, show the saved copy so the saved values
  // stay on the page instead of the unfilled original.
  const savedPath = useDocuments((s) => (path ? s.documents.get(path)?.savedPath : undefined));
  const savedRevision = useDocuments((s) =>
    path ? (s.documents.get(path)?.savedRevision ?? 0) : 0,
  );
  const pdfDoc = usePdfDocument(path, savedPath ?? path, savedRevision, fileToShow);
  const isGone = useDocuments((s) => path && s.documents.get(path)?.fileNews === "gone");

  if (error) {
    return <OpenFailed error={error} docId={docId} />;
  }
  if (isCompareMode) {
    // The left side is the file of the tab on the disk (its last saved copy).
    const left = docId === "new" ? null : fileOnDisk(decodeDocId(docId));
    return <CompareWorkspace initialLeftPath={left} />;
  }
  if (path && !pdfDoc && isGone) {
    return <OpenFailed error={{ key: "file_not_found", data: { path } }} docId={docId} />;
  }
  if (!path || !pdfDoc) {
    return <div className="p-6 text-[var(--color-text-muted)]">{t("loading")}</div>;
  }
  return (
    <div className="flex h-full min-h-0 flex-col">
      <FileNewsNotice key={`news-${path}`} docId={path} />
      <div className="min-h-0 flex-1">
        <Workspace pdf={pdfDoc.pdf} path={path} />
      </div>
      <DocumentAutosave key={path} path={path} />
      <DocumentOcr path={path} />
    </div>
  );
}

function OpenFailed({ error, docId }: { error: OpenError; docId: string }) {
  const { t } = useTranslation("common");
  const navigate = useNavigate();
  return (
    <div className="space-y-3 p-6">
      <p className="text-[var(--color-danger)]">
        {t("opening.failed_document", {
          // Every AppError key has an entry in errors.json, so translate it
          // rather than stringifying the payload. The raw fallback only runs
          // for a throw that is not an AppError at all.
          error: error.key
            ? saveErrorText({ key: error.key, data: error.data })
            : (error.raw ?? ""),
        })}
      </p>
      {/* The path is the single most useful diagnostic when an open fails and
          it was previously discarded. Shown small rather than hidden, because
          "it will not open" with no path is unactionable for the user and for
          anyone they report it to. */}
      <p className="break-all font-mono text-xs text-[var(--color-text-muted)]">{decodeDocId(docId)}</p>
      <Button onClick={() => navigate({ to: "/" })}>{t("back_to_home")}</Button>
    </div>
  );
}

/** Resolves the route's docId to an open document. Skipped in compare mode:
 * no single document is loaded there. */
function useDocumentLoader(docId: string, search: WorkspaceSearch, isCompareMode: boolean) {
  const navigate = useNavigate();
  const addDoc = useDocuments((s) => s.add);
  const setActiveDoc = useDocuments((s) => s.setActive);
  const [path, setPath] = useState<string | null>(null);
  const [error, setError] = useState<OpenError | null>(null);

  // Resolve docId to an absolute file path. "new" triggers the picker; anything
  // else is the percent-encoded absolute path and MUST be decoded first (see
  // decodeDocId above - the previous comment here claimed the router did it).
  // Skipped entirely in compare mode - we don't load a single doc.
  useEffect(() => {
    if (isCompareMode) return;
    let cancelled = false;
    (async () => {
      if (docId === "new") {
        const picked = await pickPaths({
          multiple: false,
          directory: false,
          filters: [{ name: "PDF", extensions: ["pdf"] }],
        });
        if (cancelled) return;
        const absolute = picked[0];
        if (!absolute) {
          navigate({ to: "/" });
          return;
        }
        await loadAndRegister(absolute);
        if (cancelled) return;
        // Replace history so the back button doesn't re-trigger the picker.
        navigate({
          to: "/workspace/$docId",
          params: { docId: encodeURIComponent(absolute) },
          search,
          replace: true,
        });
      } else {
        await loadAndRegister(decodeDocId(docId));
      }
    })().catch((err: unknown) => {
      // Log before rendering. The app log previously recorded nothing at all for
      // a failed open - only "logging initialized" lines - so a user reporting
      // "it will not open" left no trace anywhere to diagnose from.
      console.error("[workspace] open failed", { docId, err });
      if (cancelled) return;
      setError(toOpenError(err));
    });
    return () => {
      cancelled = true;
    };

    async function loadAndRegister(p: string) {
      await Promise.resolve();
      const cached = useDocuments.getState().documents.get(p);
      let resolvedPath: string;
      if (cached) {
        resolvedPath = cached.path;
        setActiveDoc(cached.id);
      } else {
        const opened = await commands.openDocument(p);
        if (opened.status === "error") throw opened.error;
        const doc = opened.data;
        resolvedPath = doc.path;
        addDoc({
          id: doc.path,
          path: doc.path,
          pageCount: doc.page_count,
          dirty: false,
          savedStamp: doc.stamp,
        });
        if (useWorkspace.getState().zoomByDoc[doc.path] === undefined) {
          useWorkspace.getState().setZoom(doc.path, useAppStore.getState().defaultZoom);
        }
      }
      if (!cancelled) {
        setError(null);
        setPath(resolvedPath);
      }
    }
  }, [docId, navigate, addDoc, setActiveDoc, search, isCompareMode]);

  return { path, error };
}

/** "More options" of OCR for the page on screen, and the card of the run. */
function DocumentOcr({ path }: { path: string }) {
  const open = useWorkspace((s) => s.ocrPromptOpen);
  return (
    <>
      {open && <OcrDialog path={path} />}
      <OcrCard docPath={path} />
    </>
  );
}

/** Keeps the page that was on screen when it opened. */
function OcrDialog({ path }: { path: string }) {
  const [pageIndex] = useState(() => useWorkspace.getState().activePage);
  const pageIsImage = usePageIsImage(path, pageIndex);
  const close = useWorkspace((s) => s.closeOcrPrompt);
  const { run } = useDocumentOcr(path);
  return (
    <ScanDetectedDialog
      open
      pageIndex={pageIndex}
      pageIsImage={pageIsImage}
      onClose={close}
      onRunOcr={(request) => {
        close();
        run(request);
      }}
    />
  );
}

// ---------- Compare-mode workspace shell ----------

function CompareWorkspace({ initialLeftPath }: { initialLeftPath: string | null }) {
  const { t } = useTranslation("workspace");
  const [leftPath, setLeftPath] = useState<string | null>(initialLeftPath);
  const [rightPath, setRightPath] = useState<string | null>(null);
  const [mode, setMode] = useState<"visual" | "text">("visual");
  const [outcome, setOutcome] = useState<CompareOutcome | null>(null);
  // Plan 177 A1: a result is for one pair of files, and any save in the app
  // after the start of its run makes it out of date. A result of another pair
  // counts as no result.
  const saveCount = useDocuments((s) => s.saveCount);
  const ofThisPair = outcome?.left === leftPath && outcome.right === rightPath ? outcome : null;
  const current = ofThisPair?.saves === saveCount ? ofThisPair : null;

  const ready = leftPath !== null && rightPath !== null;

  return (
    <div className="flex h-full min-h-0">
      <main className="flex-1 overflow-hidden">
        {ready ? (
          <CompareViewer
            leftPath={leftPath}
            rightPath={rightPath}
            mode={mode}
            visualResult={current?.visual ?? null}
          />
        ) : (
          <div className="flex h-full items-center justify-center text-[var(--color-text-muted)]">
            {t("compare.viewer_empty")}
          </div>
        )}
      </main>
      <aside className="w-72 shrink-0 overflow-y-auto border-l border-[var(--color-border)] bg-[var(--color-surface-raised)] p-3">
        <ComparePanel
          leftPath={leftPath}
          rightPath={rightPath}
          mode={mode}
          setLeftPath={setLeftPath}
          setRightPath={setRightPath}
          setMode={setMode}
          outcome={current}
          outdated={ofThisPair !== null && current === null}
          onOutcome={setOutcome}
        />
      </aside>
    </div>
  );
}
