// Plan 177 A6: Organize uses the page area. One grid holds each page once, with
// one selection; the tools for the selection stand above it, and the line with
// "Apply changes" below it is always in view. The staged plan lives in
// `organizeStore`, so a change of the tool or of the tab keeps it.
import { useEffect, useMemo, useRef, useState } from "react";
import type * as pdfjs from "pdfjs-dist";
import { useTranslation } from "react-i18next";
import { CircleAlert, TriangleAlert } from "lucide-react";
import { Button } from "@/components/ui/button";
import { commands } from "@/bindings";
import { usePanelDraft } from "@/hooks/usePanelDraft";
import { workingSource } from "@/lib/documentFiles";
import { commitToolOutput, saveErrorText } from "@/lib/documentSave";
import { historyStore } from "@/stores/historyStore";
import { planOf, useOrganizeStore } from "@/stores/organizeStore";
import { pickPaths } from "@/tauri/bridge";
import {
  A4_BLANK,
  buildApplyPlan,
  countChanges,
  dragGroupIds,
  duplicateSelected,
  filePageOf,
  insertAfterSelection,
  movePages,
  moveSelected,
  moveSelectedTo,
  newPlaces,
  reverse,
  rotateSelected,
  selectAll,
  selectOne,
  selectRange,
  setSelectedDeleted,
  toggleSelect,
  type OrganizeState,
} from "../tools/organizeModel";
import { InsertFromPdf, type ImportFile } from "./InsertFromPdf";
import { OrganizeGrid, type GridActions } from "./OrganizeGrid";
import { OrganizeTools, type ToolActions } from "./OrganizeTools";
import { writeOrganized } from "./writeOrganized";

interface Props {
  pdf: pdfjs.PDFDocumentProxy;
  docPath: string;
  /** The page of the document that the workspace shows, from 0. */
  activePage: number;
  onActivePage: (page: number) => void;
}

const PDF_FILTER = [{ name: "PDF", extensions: ["pdf"] }];

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** The card with the focus. It follows the active page of the workspace, and a
 * focus on a page of the document makes that page the active one. */
function useFocusCard(org: OrganizeState, activePage: number, onActivePage: (page: number) => void) {
  const cardOf = (page: number) =>
    org.pages.find((entry) => entry.originalIndex === page && !entry.duplicate)?.id ?? null;
  const [focusId, setFocusId] = useState(() => cardOf(activePage));
  const [seenPage, setSeenPage] = useState(activePage);
  if (seenPage !== activePage) {
    setSeenPage(activePage);
    if (filePageOf(org, focusId) !== activePage) setFocusId(cardOf(activePage));
  }

  function focusCard(id: string, state: OrganizeState) {
    setFocusId(id);
    const page = filePageOf(state, id);
    if (page !== null) onActivePage(page);
  }

  // An Undo can take the card away.
  const isThere = org.pages.some((page) => page.id === focusId);
  return { focusId: isThere ? focusId : cardOf(activePage), focusCard };
}

export function OrganizeView({ pdf, docPath, activePage, onActivePage }: Props) {
  const { t } = useTranslation(["tools", "common"]);
  const pageCount = pdf.numPages;
  const plan = useOrganizeStore((s) => s.byDoc[docPath]);
  // Until the saved file is loaded, the grid shows what the user applied.
  const [applied, setApplied] = useState<{ pdf: pdfjs.PDFDocumentProxy; org: OrganizeState } | null>(null);
  const isLoadingResult = applied?.pdf === pdf;
  const staged = useMemo(() => planOf(plan, pageCount), [plan, pageCount]);
  const org = isLoadingResult ? applied.org : staged;
  const { focusId, focusCard } = useFocusCard(org, activePage, onActivePage);
  const gridRef = useRef<HTMLDivElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [importFile, setImportFile] = useState<ImportFile | null>(null);
  const [moveText, setMoveText] = useState("");

  const changes = isLoadingResult ? 0 : countChanges(org, pageCount);
  const kept = org.pages.filter((page) => !page.deleted).length;
  const isLocked = busy || isLoadingResult;
  usePanelDraft(docPath, changes > 0 || importFile !== null);

  function commit(next: OrganizeState) {
    if (next === org || isLocked) return;
    const before = org;
    const put = (state: OrganizeState) =>
      useOrganizeStore.getState().setOrg(docPath, pageCount, state);
    put(next);
    if (next.pages === before.pages && next.nextId === before.nextId) return;
    historyStore.getState().push(docPath, {
      label: "organize",
      undo: () => put(before),
      redo: () => put(next),
    });
  }

  /** The plan with a selection: with none, the card with the focus. */
  function withSelection(): OrganizeState {
    return org.selectedIds.length === 0 && focusId !== null ? selectOne(org, focusId) : org;
  }

  function commitMove(from: OrganizeState, next: OrganizeState) {
    if (next === from) return;
    commit(next);
    const [first] = next.selectedIds;
    if (first === undefined) return;
    const place = newPlaces(next).get(first);
    const count = next.selectedIds.length;
    setMoveText(place === undefined ? "" : t("organize.moved", { count, place }));
    if (focusId === null || !next.selectedIds.includes(focusId)) focusCard(first, next);
  }

  const deleteOrPutBack = () => {
    const from = withSelection();
    const selected = new Set(from.selectedIds);
    const areDeleted = from.pages.every((page) => page.deleted || !selected.has(page.id));
    commit(setSelectedDeleted(from, !areDeleted));
  };
  const moveBy = (step: number) => {
    const from = withSelection();
    commitMove(from, moveSelected(from, step));
  };

  const gridActions: GridActions = {
    focusAt: (index, extend) => {
      const page = org.pages[index];
      if (page === undefined) return;
      if (extend) commit(selectRange(org, org.anchorId ?? focusId ?? page.id, page.id));
      focusCard(page.id, org);
    },
    pick: (id, { shift, ctrl }) => {
      if (shift) commit(selectRange(org, org.anchorId ?? focusId ?? id, id));
      else commit(ctrl ? toggleSelect(org, id) : selectOne(org, id));
      focusCard(id, org);
    },
    toggleFocused: () => {
      if (focusId !== null) commit(toggleSelect(org, focusId));
    },
    selectAll: () => commit(selectAll(org)),
    deleteOrPutBack,
    moveBy,
    drop: (id, slot) => {
      const from = org.selectedIds.includes(id) ? org : selectOne(org, id);
      commitMove(from, movePages(from, dragGroupIds(from, id), slot));
    },
  };

  const toolActions: ToolActions = {
    rotate: (delta) => commit(rotateSelected(org, delta)),
    duplicate: () => commit(duplicateSelected(org)),
    deleteOrPutBack,
    moveBy,
    moveTo: (place) => commitMove(org, moveSelectedTo(org, place)),
    insertBlank: () => commit(insertAfterSelection(org, [{ blank: { ...A4_BLANK } }])),
    insertFromPdf: () => void pickImport(),
    reverse: () => commit(reverse(org)),
  };

  async function pickImport() {
    setError(null);
    const [path] = await pickPaths({ multiple: false, directory: false, filters: PDF_FILTER });
    if (!path) return;
    const name = fileName(path);
    const pages = await commands.pageCountCmd(path);
    if (pages.status === "ok") {
      setImportFile({ path, name, pageCount: pages.data });
      return;
    }
    setImportFile(null);
    setError(t("organize.import_failed", { name, error: saveErrorText(pages.error) }));
  }

  function endImport() {
    setImportFile(null);
    gridRef.current?.focus();
  }

  function insertPages(pages: number[]) {
    if (importFile === null) return;
    const { path } = importFile;
    commit(insertAfterSelection(org, pages.map((page) => ({ imported: { path, page } }))));
    endImport();
  }

  async function apply() {
    setBusy(true);
    setError(null);
    try {
      const { stages } = buildApplyPlan(org);
      const result = await commitToolOutput(docPath, docPath, ".organized", (output, work) =>
        writeOrganized(workingSource(docPath), pageCount, stages, output, work),
      );
      if (result.outcome === "failed") setError(saveErrorText(result.error));
      if (result.outcome === "saved") showResult();
    } finally {
      setBusy(false);
    }
  }

  // The page on which the user worked, at its place in the new file. The
  // document knows this place only when the new file is loaded.
  const nextPage = useRef<number | null>(null);
  useEffect(() => {
    if (nextPage.current === null) return;
    onActivePage(Math.min(nextPage.current, pageCount - 1));
    nextPage.current = null;
  }, [onActivePage, pageCount, pdf]);

  function showResult() {
    nextPage.current = (newPlaces(org).get(focusId ?? "") ?? 1) - 1;
    setApplied({ pdf, org: { ...org, selectedIds: [] } });
    useOrganizeStore.getState().clear(docPath);
    historyStore.getState().clear(docPath);
    // "Apply changes" goes out of use, so the focus goes to the pages.
    gridRef.current?.focus();
  }

  const selectedCount = org.selectedIds.length;
  return (
    <section
      aria-label={t("common:tools.organize")}
      className="flex min-w-0 flex-1 flex-col"
    >
      <OrganizeTools org={org} actions={toolActions} />
      {importFile && (
        <InsertFromPdf key={importFile.path} file={importFile} onInsert={insertPages} onCancel={endImport} />
      )}
      <OrganizeGrid gridRef={gridRef} pdf={pdf} org={org} focusId={focusId} actions={gridActions} />
      <p role="status" className="sr-only">{moveText}</p>
      <footer className="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-t border-[var(--color-border)] bg-[var(--color-background)] px-3 py-2 text-[length:var(--text-sm)]">
        <span className="text-[var(--color-text-muted)]">
          {selectedCount > 0 ? t("organize.selected", { count: selectedCount }) : t("organize.hint")}
        </span>
        {kept === 0 && (
          <p role="alert" className="flex items-center gap-1.5">
            <TriangleAlert className="size-4 shrink-0" aria-hidden="true" />
            {t("organize.no_page_left")}
          </p>
        )}
        {error !== null && (
          <p role="alert" className="flex min-w-0 items-center gap-1.5 text-[var(--color-danger)]">
            <CircleAlert className="size-4 shrink-0" aria-hidden="true" />
            <span className="break-words">{error}</span>
          </p>
        )}
        <span className="ml-auto tabular-nums" data-testid="organize-changes">
          {changes === 0 ? t("organize.no_changes") : t("organize.changes", { count: changes })}
        </span>
        <Button onClick={() => void apply()} disabled={changes === 0 || kept === 0 || isLocked}>
          {busy ? t("organize.working") : t("organize.apply")}
        </Button>
      </footer>
    </section>
  );
}
