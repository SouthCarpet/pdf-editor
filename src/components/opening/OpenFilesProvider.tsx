import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { useNavigate } from "@tanstack/react-router";
import { FileUp } from "lucide-react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { documentToOpenAtStart } from "@/lib/documentToOpenAtStart";
import { filterPdfPaths } from "@/lib/fileOpening";
import { useAppStore } from "@/stores/appStore";
import { useDocuments } from "@/stores/documentStore";
import { useRecentFiles } from "@/stores/recentFilesStore";
import { useWorkspace } from "@/stores/workspaceStore";
import {
  onFileDrop,
  onOpenPaths,
  pathExists,
  pickPaths,
  startupPaths,
} from "@/tauri/bridge";
import { OpenFilesAlert, type OpenProblem } from "./OpenFilesAlert";
import { OpenFilesContext, type DropTaker, type OpenFilesContextValue } from "./openFilesContext";
import { openPaths as openDocumentPaths, type OpenPathsResult } from "./openPaths";

export function OpenFilesProvider({ children }: { children: ReactNode }) {
  const { t } = useTranslation("common");
  const navigate = useNavigate();
  /** What a drop does now: it opens the files, or a page adds them. */
  const [dropAction, setDropAction] = useState<"open" | "add" | null>(null);
  const dropTakers = useRef<DropTaker[]>([]);
  const [problem, setProblem] = useState<OpenProblem | null>(null);

  const openPaths = useCallback(
    async (paths: string[]): Promise<OpenPathsResult> => {
      setProblem(null);
      const result = await openDocumentPaths(paths, {
        listDocuments: () => useDocuments.getState().documents.values(),
        openDocument: commands.openDocument,
        addDocument: useDocuments.getState().add,
        initializeZoom: (path) => {
          const workspace = useWorkspace.getState();
          if (workspace.zoomByDoc[path] === undefined) {
            workspace.setZoom(path, useAppStore.getState().defaultZoom);
          }
        },
        focusDocument: async (path) => {
          useDocuments.getState().setActive(path);
          await navigate({
            to: "/workspace/$docId",
            params: { docId: encodeURIComponent(path) },
          });
        },
      });
      if (result.failures.length > 0) setProblem(result.failures);
      return result;
    },
    [navigate],
  );

  const sayNotFound = useCallback(
    (path: string) => setProblem([{ path, error: { key: "file_not_found", data: { path } } }]),
    [],
  );

  const browseForPdfs = useCallback(async () => {
    const selected = await pickPaths({
      multiple: true,
      directory: false,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (selected.length > 0) await openPaths(selected);
  }, [openPaths]);

  useEffect(() => {
    let disposed = false;
    let stopDropListener: (() => void) | undefined;

    onFileDrop((event) => {
      if (event.kind === "over") {
        setDropAction(dropTakers.current.length > 0 ? "add" : "open");
        return;
      }
      setDropAction(null);
      if (event.kind !== "drop") return;
      const taker = dropTakers.current.at(-1);
      if (taker) {
        taker(event.paths);
        return;
      }

      const hasIgnoredFiles = filterPdfPaths(event.paths).length !== event.paths.length;
      void openPaths(event.paths).then((result) => {
        if (disposed || result.failures.length > 0) return;
        if (hasIgnoredFiles) setProblem(t("opening.non_pdf_ignored"));
      });
    })
      .then((stop) => {
        if (disposed) stop();
        else stopDropListener = stop;
      })
      .catch(() => {
        // Browser-only Vite preview has no Tauri event channel.
      });

    return () => {
      disposed = true;
      stopDropListener?.();
    };
  }, [openPaths, t]);

  useEffect(() => {
    let disposed = false;
    let stopOpenPathsListener: (() => void) | undefined;

    onOpenPaths((paths) => {
      if (!disposed) void openPaths(paths);
    })
      .then((stop) => {
        if (disposed) stop();
        else stopOpenPathsListener = stop;
      })
      .catch(() => {
        // Browser-only Vite preview has no Tauri event channel.
      });

    void (async () => {
      const initialPaths = await startupPaths().catch(() => []);
      if (disposed) return;
      if (initialPaths.length > 0) {
        await openPaths(initialPaths);
        return;
      }
      if (!useAppStore.getState().openLastDocumentAtStart) return;

      try {
        await useRecentFiles.getState().refresh();
      } catch {
        return;
      }
      if (disposed) return;
      const files = useRecentFiles.getState().files;
      const candidate = files[0]?.path;
      if (!candidate) return;

      const onDisk = await pathExists(candidate).catch(() => false);
      if (disposed) return;
      const toOpen = documentToOpenAtStart(
        useAppStore.getState().openLastDocumentAtStart,
        files,
        (path) => path === candidate && onDisk,
      );
      if (toOpen) await openPaths([toOpen]);
    })();

    return () => {
      disposed = true;
      stopOpenPathsListener?.();
    };
  }, [openPaths]);

  const takeDrops = useCallback((taker: DropTaker) => {
    dropTakers.current.push(taker);
    return () => {
      dropTakers.current = dropTakers.current.filter((other) => other !== taker);
    };
  }, []);

  const contextValue: OpenFilesContextValue = { browseForPdfs, openPaths, sayNotFound, takeDrops };

  return (
    <OpenFilesContext.Provider value={contextValue}>
      {children}

      {dropAction && (
        <div className="pointer-events-none fixed inset-3 z-40 flex items-center justify-center rounded-xl border-2 border-dashed border-[var(--color-accent)] bg-[var(--color-surface-raised)]/95 text-[var(--color-text)]">
          <div className="flex flex-col items-center gap-3 text-center">
            <FileUp className="h-9 w-9" />
            <div>
              <p className="font-semibold">
                {dropAction === "add" ? t("opening.drop_add_title") : t("opening.drop_title")}
              </p>
              {dropAction === "open" && (
                <p className="mt-1 text-sm text-[var(--color-text-muted)]">
                  {t("opening.drop_description_tabs")}
                </p>
              )}
            </div>
          </div>
        </div>
      )}

      {problem && <OpenFilesAlert problem={problem} onClose={() => setProblem(null)} />}
    </OpenFilesContext.Provider>
  );
}
