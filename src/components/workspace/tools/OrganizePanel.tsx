// Phase 11 Task 63 / plan 062 T5.1 — Organize panel.
//
// Grid of page thumbnails with group drag-and-drop, Shift-range / Ctrl-toggle
// selection, reverse, duplicate, insert-from-PDF, and per-page rotate / delete
// / insert-blank / keyboard move. Staging lives in organizeModel; Apply flushes
// the plan (reorder → extract/merge imports → blanks → rotate) then
// historyStore.clear (T2.2: Apply drops the document history).
import { useMemo, useState, type DragEvent, type MouseEvent } from "react";
import type * as pdfjs from "pdfjs-dist";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { commands } from "@/bindings";
import {
  commitToolOutput,
  latestSavedSource,
  saveErrorMessageKey,
  type ToolError,
  type ToolWriteResult,
} from "@/lib/documentSave";
import { cn } from "@/lib/utils";
import { historyStore } from "@/stores/historyStore";
import { useOrganizeStore } from "@/stores/organizeStore";
import { pickPaths } from "@/tauri/bridge";
import { PdfViewer } from "../PdfViewer";
import { parsePageRanges } from "./extractSelection";
import {
  buildApplyPlan,
  createOrganizeState,
  deleteSelected,
  dragGroupIds,
  duplicate,
  insertBlankAfter,
  insertFrom,
  isOrganizeDirty,
  mergeImportSplit,
  movePages,
  reverse,
  rotatePage,
  selectOne,
  selectRange,
  toggleDeleted,
  toggleSelect,
  type ApplyStage,
  type OrganizeState,
} from "./organizeModel";

interface Props {
  pdf: pdfjs.PDFDocumentProxy;
  docPath: string;
}

const PDF_FILTER = [{ name: "PDF", extensions: ["pdf"] }];

/** A command of an Organize run failed; `error` is the command's error. */
class StageFailed extends Error {
  constructor(readonly error: ToolError) {
    super(error.key);
  }
}

/**
 * One Organize run. It applies the stages of an `ApplyPlan`, one tool
 * command for each stage, and writes every stage into a new file in the app
 * work folder, never next to the user's file (spec 6.8). `made` lists every
 * work file that the run asked for, so the caller can delete all of them.
 */
class OrganizeRun {
  readonly made: string[] = [];
  private pendingExtract: { path: string; count: number } | null = null;
  private hasCurrent = false;

  constructor(
    public current: string,
    private pageCount: number,
  ) {}

  async applyAll(stages: ApplyStage[]): Promise<void> {
    for (const stage of stages) await this.applyStage(stage);
  }

  /** Runs `write` into a new work file and gives the path of that file. */
  private async toWorkFile(
    label: string,
    write: (output: string) => Promise<ToolWriteResult>,
  ): Promise<string> {
    const path = await commands.workFilePath(label);
    if (path.status === "error") throw new StageFailed(path.error);
    this.made.push(path.data);
    const result = await write(path.data);
    if (result.status === "error") throw new StageFailed(result.error);
    return path.data;
  }

  private async applyStage(stage: ApplyStage): Promise<void> {
    const input = this.current;
    const job_id = crypto.randomUUID();
    switch (stage.type) {
      case "reorder":
        this.current = await this.toWorkFile("reorder", (output) =>
          commands.reorderPagesCmd({ input, output, new_order: stage.new_order, job_id }),
        );
        this.pageCount = stage.new_order.length;
        this.hasCurrent = true;
        return;
      case "extract_import": {
        const { pages } = stage;
        const path = await this.toWorkFile("extract", (output) =>
          commands.extractPagesCmd({ input: stage.input, pages, output, job_id }),
        );
        this.pendingExtract = { path, count: pages.length };
        return;
      }
      case "merge_import":
        return this.merge(stage.after_page_index);
      case "insert_blank": {
        const { after_page_index, width, height } = stage;
        this.current = await this.toWorkFile("blank", (output) =>
          commands.insertBlankPageCmd({ input, output, after_page_index, width, height, job_id }),
        );
        this.pageCount += 1;
        this.hasCurrent = true;
        return;
      }
      case "rotate":
        this.current = await this.toWorkFile("rotate", (output) =>
          commands.rotatePagesCmd({ input, output, rotations: stage.rotations, job_id }),
        );
    }
  }

  private async merge(afterPageIndex: number): Promise<void> {
    const extracted = this.pendingExtract;
    if (!extracted) return;
    this.pendingExtract = null;
    if (!this.hasCurrent || this.pageCount === 0) {
      this.current = extracted.path;
      this.pageCount = extracted.count;
      this.hasCurrent = true;
      return;
    }
    const inputs = await this.mergeInputs(afterPageIndex, extracted.path);
    this.current = await this.toWorkFile("merge", (output) =>
      commands.mergePdfsCmd({ inputs, output, job_id: crypto.randomUUID() }),
    );
    this.pageCount += extracted.count;
  }

  /** The files to merge, in order, so the import lands after `afterPageIndex`. */
  private async mergeInputs(afterPageIndex: number, imported: string): Promise<string[]> {
    const split = mergeImportSplit(afterPageIndex, this.pageCount);
    if (split.mode === "prepend") return [imported, this.current];
    if (split.mode === "append") return [this.current, imported];
    const input = this.current;
    const extract = (label: string, pages: number[]) =>
      this.toWorkFile(label, (output) =>
        commands.extractPagesCmd({ input, pages, output, job_id: crypto.randomUUID() }),
      );
    const prefix = await extract("prefix", split.prefix);
    const suffix = await extract("suffix", split.suffix);
    return [prefix, imported, suffix];
  }
}

/**
 * The `write` step of an Organize save: it applies `stages` to `source` in
 * work files and copies the result to `output`. The stage files are deleted
 * after a success and after a failure.
 */
async function writeOrganized(
  source: string,
  pageCount: number,
  stages: ApplyStage[],
  output: string,
): Promise<ToolWriteResult> {
  const run = new OrganizeRun(source, pageCount);
  try {
    await run.applyAll(stages);
    return await commands.saveDocument(run.current, output);
  } catch (e) {
    if (e instanceof StageFailed) return { status: "error", error: e.error };
    throw e;
  } finally {
    if (run.made.length > 0) await commands.deleteWorkFiles(run.made);
  }
}

export function OrganizePanel({ pdf, docPath }: Props) {
  const { t } = useTranslation(["common", "tools"]);
  // Staged plan lives in `organizeStore`, not local state (plan 062 final
  // fix wave F4). The panel unmounts on a tool switch and remounts later;
  // the store outlives it, so an undo/redo pushed while the panel was open
  // still applies once the panel is gone.
  const storedBundle = useOrganizeStore((s) => s.byDoc[docPath]);
  const org =
    storedBundle !== undefined && storedBundle.pdf === pdf
      ? storedBundle.org
      : createOrganizeState(pdf.numPages);

  const [dragIds, setDragIds] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [pendingImport, setPendingImport] = useState<{
    path: string;
    pageCount: number;
  } | null>(null);
  const [rangeText, setRangeText] = useState("1");

  const dirty = useMemo(
    () => isOrganizeDirty(org, pdf.numPages),
    [org, pdf.numPages],
  );

  function setOrg(next: OrganizeState) {
    useOrganizeStore.getState().setOrg(docPath, pdf, next);
  }

  function commit(next: OrganizeState) {
    if (next === org) return;
    const before = org;
    setOrg(next);
    if (next.pages === before.pages && next.nextId === before.nextId) return;
    historyStore.getState().push(docPath, {
      label: "organize",
      undo: () => useOrganizeStore.getState().setOrg(docPath, pdf, before),
      redo: () => useOrganizeStore.getState().setOrg(docPath, pdf, next),
    });
  }

  function onCardClick(event: MouseEvent, id: string) {
    if (event.shiftKey) {
      event.preventDefault();
      commit(selectRange(org, org.anchorId ?? id, id));
      return;
    }
    if (event.ctrlKey || event.metaKey) {
      commit(toggleSelect(org, id));
      return;
    }
    commit(selectOne(org, id));
  }

  function onDragStart(event: DragEvent, id: string) {
    const group = dragGroupIds(org, id);
    setDragIds(group);
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", group.join(","));
    if (group.length > 1) {
      const ghost = document.createElement("div");
      ghost.textContent = t("organize.drag_count", { ns: "tools", count: group.length });
      ghost.style.position = "absolute";
      ghost.style.top = "-1000px";
      ghost.style.padding = "4px 8px";
      ghost.style.background = "var(--color-surface-raised)";
      ghost.style.border = "1px solid var(--color-border)";
      document.body.appendChild(ghost);
      event.dataTransfer.setDragImage(ghost, 16, 16);
      requestAnimationFrame(() => ghost.remove());
    }
  }

  function onDrop(targetId: string) {
    if (dragIds === null || dragIds.length === 0) {
      setDragIds(null);
      return;
    }
    const targetIndex = org.pages.findIndex((page) => page.id === targetId);
    if (targetIndex >= 0) commit(movePages(org, dragIds, targetIndex));
    setDragIds(null);
  }

  function moveUp(index: number) {
    const page = org.pages[index];
    if (!page || index === 0) return;
    commit(movePages(org, [page.id], index - 1));
  }
  function moveDown(index: number) {
    const page = org.pages[index];
    if (!page || index >= org.pages.length - 1) return;
    commit(movePages(org, [page.id], index + 2));
  }

  function duplicateSelected() {
    let next = org;
    for (const id of org.pages
      .filter((page) => org.selectedIds.includes(page.id))
      .map((page) => page.id)
      .reverse()) {
      next = duplicate(next, id);
    }
    commit(next);
  }

  async function pickImport() {
    const selected = await pickPaths({
      multiple: false,
      directory: false,
      filters: PDF_FILTER,
    });
    const path = selected[0];
    if (!path) return;
    const opened = await commands.openDocument(path);
    const pageCount = opened.status === "ok" ? opened.data.page_count : 1;
    setPendingImport({ path, pageCount });
    setRangeText("1");
  }

  function confirmImport() {
    if (!pendingImport) return;
    const indices = [...parsePageRanges(rangeText, pendingImport.pageCount)].sort(
      (a, b) => a - b,
    );
    if (indices.length === 0) return;
    const selectedIndexes = org.selectedIds
      .map((id) => org.pages.findIndex((page) => page.id === id))
      .filter((index) => index >= 0);
    const afterIndex =
      selectedIndexes.length > 0
        ? Math.max(...selectedIndexes)
        : org.pages.length - 1;
    commit(
      insertFrom(
        org,
        afterIndex,
        indices.map((page) => ({
          imported: { path: pendingImport.path, page },
        })),
      ),
    );
    setPendingImport(null);
  }

  function showError(error: ToolError) {
    const saveKey = saveErrorMessageKey(error);
    setErr(
      saveKey
        ? t(saveKey)
        : t(`errors:${error.key}`, {
            ...((error.data as Record<string, unknown> | null) ?? {}),
            defaultValue: error.key,
          }),
    );
  }

  async function apply() {
    setBusy(true);
    setErr(null);
    try {
      // Plan 177 A1 (spec 6.8): Organize starts from the file the tab shows
      // and saves through the shared tool save path.
      const source = latestSavedSource(docPath);
      const { stages } = buildApplyPlan(org);
      const { outcome, error } = await commitToolOutput(docPath, docPath, ".organized", (output) =>
        writeOrganized(source, pdf.numPages, stages, output),
      );
      if (error) showError(error);
      if (outcome === "saved") historyStore.getState().clear(docPath);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-3">
      <h3 className="text-sm font-medium">{t("tools.organize")}</h3>
      <p className="text-xs text-[var(--color-text-muted)]">
        {t("organize.hint", { ns: "tools" })}
      </p>
      <div className="flex flex-wrap gap-1">
        <Button
          variant="outline"
          onClick={() => commit(reverse(org))}
          disabled={org.pages.length < 2}
        >
          {t("organize.reverse", { ns: "tools" })}
        </Button>
        <Button
          variant="outline"
          onClick={duplicateSelected}
          disabled={org.selectedIds.length === 0}
        >
          {t("organize.duplicate", { ns: "tools" })}
        </Button>
        <Button variant="outline" onClick={() => void pickImport()}>
          {t("organize.insert_from_pdf", { ns: "tools" })}
        </Button>
        <Button
          variant="outline"
          onClick={() => commit(deleteSelected(org))}
          disabled={org.selectedIds.length === 0}
        >
          {t("organize.delete_selected", { ns: "tools" })}
        </Button>
      </div>
      {pendingImport && (
        <div className="flex flex-wrap items-end gap-2">
          <label className="flex flex-col text-xs">
            {t("organize.range_label", { ns: "tools" })}
            <input
              value={rangeText}
              onChange={(event) => setRangeText(event.target.value)}
              placeholder={t("organize.range_placeholder", { ns: "tools" })}
              className="k-input min-w-0 w-full"
            />
          </label>
          <Button onClick={confirmImport}>
            {t("organize.insert_confirm", { ns: "tools" })}
          </Button>
        </div>
      )}
      <div
        role="listbox"
        aria-multiselectable="true"
        className="grid max-h-[480px] grid-cols-2 gap-2 overflow-auto"
      >
        {org.pages.map((page, index) => {
          const selected = org.selectedIds.includes(page.id);
          return (
            <div
              key={page.id}
              role="option"
              aria-selected={selected}
              draggable
              onClick={(event) => onCardClick(event, page.id)}
              onDragStart={(event) => onDragStart(event, page.id)}
              onDragOver={(event) => event.preventDefault()}
              onDrop={() => onDrop(page.id)}
              onDragEnd={() => setDragIds(null)}
              className={cn(
                "relative flex flex-col items-center border border-[var(--color-border)] bg-[var(--color-surface-raised)] p-1 text-xs",
                page.deleted && "opacity-30 line-through",
                selected && "bg-[var(--color-accent-soft)] font-bold text-[var(--color-accent-soft-foreground)]",
                dragIds?.includes(page.id) && "outline-2 outline-[var(--color-focus)]",
              )}
            >
              {page.blank ? (
                <div className="flex h-24 w-16 items-center justify-center border border-dashed text-[10px] text-[var(--color-text-muted)]">
                  {t("organize.blank", { ns: "tools" })}
                </div>
              ) : page.imported ? (
                <div className="flex h-24 w-16 items-center justify-center border border-dashed text-[10px] text-[var(--color-text-muted)]">
                  {t("organize.imported", { ns: "tools" })}
                </div>
              ) : (
                <div
                  style={{
                    transform: `rotate(${page.rotation}deg)`,
                    transformOrigin: "center",
                  }}
                >
                  <PdfViewer pdf={pdf} pageIndex={page.originalIndex ?? 0} zoom={0.18} />
                </div>
              )}
              <div
                className="mt-1 flex flex-wrap items-center gap-1"
                onClick={(event) => event.stopPropagation()}
              >
                <button
                  type="button"
                  title={t("organize.move_up", { ns: "tools" })}
                  aria-label={t("organize.move_up", { ns: "tools" })}
                  className="rounded px-1 text-xs hover:bg-[var(--color-surface-active)]"
                  onClick={() => moveUp(index)}
                  disabled={index === 0}
                >
                  ↑
                </button>
                <button
                  type="button"
                  title={t("organize.move_down", { ns: "tools" })}
                  aria-label={t("organize.move_down", { ns: "tools" })}
                  className="rounded px-1 text-xs hover:bg-[var(--color-surface-active)]"
                  onClick={() => moveDown(index)}
                  disabled={index === org.pages.length - 1}
                >
                  ↓
                </button>
                <button
                  type="button"
                  title={t("organize.rotate_left", { ns: "tools" })}
                  aria-label={t("organize.rotate_left", { ns: "tools" })}
                  className="rounded px-1 text-xs hover:bg-[var(--color-surface-active)]"
                  onClick={() => commit(rotatePage(org, page.id, 270))}
                >
                  ⟲
                </button>
                <button
                  type="button"
                  title={t("organize.rotate_right", { ns: "tools" })}
                  aria-label={t("organize.rotate_right", { ns: "tools" })}
                  className="rounded px-1 text-xs hover:bg-[var(--color-surface-active)]"
                  onClick={() => commit(rotatePage(org, page.id, 90))}
                >
                  ⟳
                </button>
                <button
                  type="button"
                  title={t("organize.rotate_180", { ns: "tools" })}
                  aria-label={t("organize.rotate_180", { ns: "tools" })}
                  className="rounded px-1 text-xs hover:bg-[var(--color-surface-active)]"
                  onClick={() => commit(rotatePage(org, page.id, 180))}
                >
                  ⇅
                </button>
                <button
                  type="button"
                  title={
                    page.deleted
                      ? t("organize.undo_delete", { ns: "tools" })
                      : t("organize.delete", { ns: "tools" })
                  }
                  aria-label={
                    page.deleted
                      ? t("organize.undo_delete", { ns: "tools" })
                      : t("organize.delete", { ns: "tools" })
                  }
                  className="rounded px-1 text-xs hover:bg-[var(--color-danger-soft)] hover:text-[var(--color-danger)]"
                  onClick={() => commit(toggleDeleted(org, page.id))}
                >
                  ✕
                </button>
                <button
                  type="button"
                  title={t("organize.insert_blank_after", { ns: "tools" })}
                  aria-label={t("organize.insert_blank_after", { ns: "tools" })}
                  className="rounded px-1 text-xs hover:bg-[var(--color-surface-active)]"
                  onClick={() => commit(insertBlankAfter(org, page.id))}
                >
                  +
                </button>
              </div>
            </div>
          );
        })}
      </div>
      <Button onClick={() => void apply()} disabled={!dirty || busy}>
        {busy
          ? t("organize.working", { ns: "tools" })
          : t("organize.apply", { ns: "tools" })}
      </Button>
      {err && <p className="text-xs text-[var(--color-danger)]">{err}</p>}
    </div>
  );
}
