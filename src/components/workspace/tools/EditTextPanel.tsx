// Phase 12 Task 68: Edit Tier 3 (real inline text edit, Delta S).
//
// Workflow: enumerate text runs via extract_runs_cmd, let the user pick a
// run + type new text. Save invokes replace_run_cmd which performs the
// real in-place Tj/TJ rewrite with original styling preserved. If the font
// encoding cannot be inverted (EncodingMismatch), the panel surfaces a
// clear banner and offers the explicit redaction-style fallback as a
// separate button (never auto-substituted).
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { commands, type TextRun } from "@/bindings";
import { useAutosave } from "@/hooks/useAutosave";
import {
  commitToolOutput,
  saveErrorMessageKey,
  type SaveResult,
  type ToolError,
  type ToolWriteResult,
} from "@/lib/documentSave";
import { useDocuments } from "@/stores/documentStore";
import { useWorkspace } from "@/stores/workspaceStore";

interface Props {
  docPath: string;
}

interface RunEdit {
  newText: string;
}

export function EditTextPanel({ docPath }: Props) {
  const { t } = useTranslation("common");
  const setEditSubTool = useWorkspace((s) => s.setEditSubTool);
  const requestAutoDetectForms = useWorkspace((s) => s.requestAutoDetectForms);
  const openOcrPrompt = useWorkspace((s) => s.openOcrPrompt);
  // Plan 177 A1: the file the open tab shows. After an Apply the tab shows
  // the saved file, so the next edit starts from it and keeps the first one.
  const source = useDocuments((s) => s.documents.get(docPath)?.savedPath ?? docPath);
  // Fix round 1, finding 4: a save over the shown file keeps its path but
  // writes new bytes, so the runs are read again for each saved revision.
  const savedRevision = useDocuments((s) => s.documents.get(docPath)?.savedRevision ?? 0);
  const loadKey = `${source}\u0000${savedRevision}`;
  // Combined fetch state - single useState avoids cascading effect-setState.
  const [docState, setDocState] = useState<{
    key: string;
    runs: TextRun[];
    loading: boolean;
  }>({ key: loadKey, runs: [], loading: true });
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
  const [edit, setEdit] = useState<RunEdit>({ newText: "" });
  const [lastSelectedKey, setLastSelectedKey] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [showRedactionFallback, setShowRedactionFallback] = useState(false);
  // Plan 050 task D2-UX-2 (R1): typed-but-not-yet-Applied text is real
  // unsaved work - closing the app or the tab must not lose it silently.
  // Reported into `documentStore.dirty`, the generic "other unsaved edit"
  // source `hasUnsavedWork` already reads: the draft lives only in this
  // panel until Apply saves it to the file the user picks (plan 177 A1:
  // then the tab shows that file).
  const [textDraftDirty, setTextDraftDirty] = useState(false);
  const markDirty = useDocuments((s) => s.markDirty);
  // Delta W §4: when the user wants to add text where there is no
  // editable run, show a popover offering to switch to the annotations
  // sub-tool (FreeText) at the click location.
  const [showEmptyAreaPrompt, setShowEmptyAreaPrompt] = useState(false);
  // Plan 050 task D2-UX (R4): whether this document has no text layer at
  // all, so "no editable text runs" can say why instead of just stating it.
  const [scanState, setScanState] = useState<{ key: string; isScanned: boolean }>({
    key: loadKey,
    isScanned: false,
  });

  // Reset state inline (not in an effect) when the shown file or its saved
  // bytes change.
  if (docState.key !== loadKey) {
    setDocState({ key: loadKey, runs: [], loading: true });
    setSelectedIndex(null);
    setLastSelectedKey(null);
    setTextDraftDirty(false);
  }

  useEffect(() => {
    let cancelled = false;
    (async () => {
      const r = await commands.extractRunsCmd(source);
      if (cancelled) return;
      if (r.status === "ok") {
        setDocState({ key: loadKey, runs: r.data, loading: false });
      } else {
        setErr(JSON.stringify(r.error));
        setDocState({ key: loadKey, runs: [], loading: false });
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [source, loadKey]);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      const r = await commands.detectScannedPdf(source);
      if (cancelled) return;
      setScanState({ key: loadKey, isScanned: r.status === "ok" && r.data.is_likely_scanned });
    })();
    return () => {
      cancelled = true;
    };
  }, [source, loadKey]);

  useEffect(() => {
    markDirty(docPath, textDraftDirty);
    return () => {
      markDirty(docPath, false);
    };
  }, [docPath, textDraftDirty, markDirty]);

  const isScanned = scanState.key === loadKey && scanState.isScanned;

  function onFindFields() {
    setEditSubTool("forms");
    requestAutoDetectForms();
  }

  useAutosave(docPath, { tool: "text", selectedIndex, edit }, 5000);

  const runs = docState.runs;
  const loading = docState.loading;
  const selected = selectedIndex !== null ? runs[selectedIndex] : null;
  // Sync the edit state when the user changes selection - derived inline,
  // not via an effect.
  const selectedKey = selected ? `${selected.page}-${selected.operator_index}` : null;
  if (selectedKey !== lastSelectedKey) {
    setLastSelectedKey(selectedKey);
    setEdit({ newText: selected?.text ?? "" });
    setShowRedactionFallback(false);
    setTextDraftDirty(false);
  }

  /** Saves one edit through the shared tool save path (spec 6.8). */
  async function commitEdit(
    write: (output: string) => Promise<ToolWriteResult>,
  ): Promise<SaveResult> {
    setBusy(true);
    setErr(null);
    try {
      const result = await commitToolOutput(docPath, docPath, ".edited", write);
      if (result.outcome === "saved") setTextDraftDirty(false);
      return result;
    } finally {
      setBusy(false);
    }
  }

  /** A readable message for a failed save, else the panel's own text. */
  function errorText(error: ToolError, fallback: string): string {
    const key = saveErrorMessageKey(error);
    return key ? t(key) : fallback;
  }

  async function onApply() {
    if (selected === null || !edit.newText) return;
    const { page, operator_index } = selected;
    const new_text = edit.newText;
    const result = await commitEdit((output) =>
      commands.replaceRunCmd({
        input: source,
        output,
        page_index: page,
        operator_index,
        new_text,
        job_id: crypto.randomUUID(),
      }),
    );
    if (result.outcome !== "failed") return;
    const { error } = result;
    const detail = (error.data as { detail?: string } | null)?.detail;
    setErr(errorText(error, detail ?? JSON.stringify(error)));
    if (error.key === "encoding_mismatch") setShowRedactionFallback(true);
  }

  async function onApplyRedaction() {
    if (selected === null || !edit.newText) return;
    const { page, bbox, font_size } = selected;
    const new_text = edit.newText;
    const result = await commitEdit((output) =>
      commands.replaceRunRedactionCmd({
        input: source,
        output,
        page_index: page,
        rect: bbox,
        new_text,
        font_size,
        job_id: crypto.randomUUID(),
      }),
    );
    if (result.outcome === "failed") {
      setErr(errorText(result.error, JSON.stringify(result.error)));
    }
  }

  return renderPanel();

  function renderPanel() {
    return (
      <div className="space-y-3">
        <h3 className="text-sm font-medium">
          {t("tools.edit")}: {t("workspace:tools.edit_text")}
        </h3>
        <p className="text-xs text-[var(--color-text-muted)]">
          {t("workspace:edit_text.description")}
        </p>

        {renderRuns()}

        {renderSelected()}
        {/* Delta W §4: click-on-empty-area workflow.
          When no run is selected (either none picked yet, or user wants to
          add new text), offer to switch to annotations + FreeText. */}
        {selected === null && !loading && (
          <div className="space-y-2 border-t border-[var(--color-border)] pt-3">
            <p className="text-[11px] text-[var(--color-text-muted)]">
              {t("workspace:edit_text.empty_area_hint")}
            </p>
            {!showEmptyAreaPrompt ? (
              <Button
                variant="outline"
                className="w-full"
                onClick={() => setShowEmptyAreaPrompt(true)}
              >
                {t("workspace:edit_text.add_new_text")}
              </Button>
            ) : (
              <div className="rounded border border-[var(--color-focus)] bg-[var(--color-accent-soft)] p-2 text-[11px] text-[var(--color-accent-soft-foreground)]">
                <p className="font-medium">{t("workspace:edit_text.empty_area_title")}</p>
                <p className="mb-2">{t("workspace:edit_text.empty_area_switch")}</p>
                <div className="flex gap-1">
                  <Button
                    onClick={() => {
                      setShowEmptyAreaPrompt(false);
                      setEditSubTool("annotations");
                    }}
                  >
                    {t("workspace:edit_text.add_freetext")}
                  </Button>
                  <Button variant="ghost" onClick={() => setShowEmptyAreaPrompt(false)}>
                    {t("common:cancel")}
                  </Button>
                </div>
              </div>
            )}
          </div>
        )}

        {err && <p className="text-xs text-[var(--color-danger)]">{err}</p>}
      </div>
    );
  }

  function renderRuns() {
    return (
      <div className="max-h-[200px] overflow-auto rounded border border-[var(--color-border)]">
        {loading && (
          <p className="px-2 py-1 text-xs text-[var(--color-text-muted)]">
            {t("workspace:edit_text.loading_runs")}
          </p>
        )}
        {!loading && runs.length === 0 && !isScanned && (
          <p className="px-2 py-1 text-xs text-[var(--color-text-muted)]">
            {t("workspace:edit_text.no_runs")}
          </p>
        )}
        {!loading && runs.length === 0 && isScanned && (
          <div className="space-y-2 p-2">
            <p className="text-xs font-medium">{t("workspace:edit_text.scanned_title")}</p>
            <p className="text-[11px] leading-relaxed text-[var(--color-text-muted)]">
              {t("workspace:edit_text.scanned_explanation")}
            </p>
            <div className="flex gap-1">
              <Button onClick={onFindFields}>
                {t("workspace:edit_text.find_fields")}
              </Button>
              <Button variant="outline" onClick={openOcrPrompt}>
                {t("workspace:edit_text.run_ocr")}
              </Button>
            </div>
          </div>
        )}
        {runs.map((r, i) => (
          <button
            key={`${r.page}-${r.operator_index}`}
            onClick={() => setSelectedIndex(i)}
            className={`block w-full truncate px-2 py-1 text-left text-xs hover:bg-[var(--color-surface-hover)] ${selectedIndex === i
                ? "bg-[var(--color-accent-soft)] text-[var(--color-accent-soft-foreground)]"
                : ""
              }`}
            title={r.font}
          >
            <span className="text-[var(--color-text-muted)]">p{r.page + 1}</span> {r.text.slice(0, 60)}
          </button>
        ))}
      </div>
    );
  }

  function renderSelected() {
    if (!selected) return null;
    return (
      <>
        <label className="block text-xs">
          <span className="text-[var(--color-text-muted)]">
            {t("workspace:edit_text.new_text")}
          </span>
          <input
            type="text"
            value={edit.newText}
            onChange={(e) => {
              setEdit({ newText: e.target.value });
              setTextDraftDirty(true);
            }}
            className="k-input min-w-0 w-full"
          />
        </label>
        <p className="text-[10px] text-[var(--color-text-muted)]">
          Font: {selected.font} ({(selected.font_size ?? 12).toFixed(1)}pt)
        </p>
        <Button disabled={busy || !edit.newText} onClick={onApply} className="w-full">
          {busy ? "Applying…" : "Apply (preserve styling)"}
        </Button>
        {showRedactionFallback && (
          <div className="rounded border border-[var(--color-warning)] bg-[var(--color-warning-soft)] p-2 text-[11px] text-[var(--color-text)]">
            <p className="font-medium">{t("workspace:edit_text.encoding_error_title")}</p>
            <p>{t("workspace:edit_text.encoding_error_explanation")}</p>
            <Button variant="outline" onClick={onApplyRedaction} className="mt-1">
              {t("workspace:edit_text.use_redaction")}
            </Button>
          </div>
        )}
      </>
    );
  }
}
