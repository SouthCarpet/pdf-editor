// Phase 14 Task 76: preset bar (save / load / delete).
//
// Hooked up to commands.pipelinePreset{Create,List,Get,Update,Delete}.
// The "Save" button opens a small dialog (name + optional description).
// The "Load" dialog lists all presets; clicking one replaces the
// current draft. Its "Delete" button asks before deleting, in a dialog that
// names the preset and its step count (R14).
import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Edge } from "@xyflow/react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { commands, type PipelinePreset } from "@/bindings";
import { usePipelineStore, type PipelineEditorNode } from "@/stores/pipelineStore";
import { nodeKindByKey } from "@/pipeline/nodeKinds";
import { presetErrorText } from "@/pipeline/nodeLabels";
import { savedConfig } from "@/pipeline/savedSteps";
import { commandErrorText } from "@/lib/saveError";
import { ConfirmDeleteDialog } from "@/components/projects/ConfirmDeleteDialog";
import { useCountLabels } from "@/components/projects/useCountLabels";

interface DraftGraph {
  nodes: Array<{
    id: string;
    type: string;
    position: { x: number; y: number };
    data: PipelineEditorNode["data"];
  }>;
  edges: Array<{
    id: string;
    source: string;
    target: string;
  }>;
}

function unwrap<T>(r: { status: "ok"; data: T } | { status: "error"; error: unknown }): T {
  if (r.status === "ok") return r.data;
  throw new Error(commandErrorText(r.error));
}

export function PipelinePresetBar({ onLoaded }: { onLoaded?: () => void }) {
  const { t } = useTranslation("pipeline");
  const nodes = usePipelineStore((s) => s.nodes);
  const edges = usePipelineStore((s) => s.edges);
  const loadGraph = usePipelineStore((s) => s.loadGraph);

  const [presets, setPresets] = useState<PipelinePreset[]>([]);
  const [open, setOpen] = useState<"none" | "save" | "load">("none");
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pendingDelete, setPendingDelete] = useState<PipelinePreset | null>(null);
  const counts = useCountLabels();

  async function refresh() {
    try {
      const list = unwrap(await commands.pipelinePresetList());
      setPresets(list);
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    // The lint rule flags any direct setState reachable from the effect
    // body. Queue the load on a microtask so it lands after the render
    // commit and out of the cascading-render zone.
    void Promise.resolve().then(() => {
      void refresh();
    });
  }, []);

  /** An error of the other dialog is no news here. */
  function show(next: "save" | "load") {
    setError(null);
    setOpen(next);
  }

  async function handleSave() {
    if (!name.trim()) {
      setError(t("preset_name_required"));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const graph: DraftGraph = {
        nodes: nodes.map((n) => ({
          id: n.id,
          type: n.type ?? "pipeline_node",
          position: n.position,
          data: n.data,
        })),
        edges: edges.map((e) => ({
          id: e.id,
          source: e.source,
          target: e.target,
        })),
      };
      await unwrap(
        await commands.pipelinePresetCreate({
          name: name.trim(),
          description: description.trim() || null,
          graph_json: JSON.stringify(graph),
        })
      );
      setName("");
      setDescription("");
      setOpen("none");
      await refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function handleLoad(p: PipelinePreset) {
    setBusy(true);
    setError(null);
    try {
      const parsed: DraftGraph = JSON.parse(p.graph_json);
      // Rebuild the editor nodes with their stored config + label.
      const loadedNodes: PipelineEditorNode[] = parsed.nodes.map((n) => ({
        id: n.id,
        type: "pipeline_node",
        position: n.position,
        data: {
          ...n.data,
          config: savedConfig(n.data.config),
          label: nodeKindByKey(n.data.kind).label,
        },
      }));
      const loadedEdges: Edge[] = parsed.edges.map((e) => ({
        id: e.id,
        source: e.source,
        target: e.target,
      }));
      loadGraph(loadedNodes, loadedEdges);
      setOpen("none");
      onLoaded?.();
    } catch (e) {
      setError(t("preset_load_failed", { error: presetErrorText(t, e) }));
    } finally {
      setBusy(false);
    }
  }

  async function handleDelete(p: PipelinePreset) {
    setPendingDelete(null);
    setBusy(true);
    setError(null);
    try {
      await unwrap(await commands.pipelinePresetDelete(p.id));
      await refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <Button variant="outline" size="sm" onClick={() => show("load")}>
        {t("load_preset")}
      </Button>
      <Button
        variant="outline"
        size="sm"
        onClick={() => show("save")}
        disabled={nodes.length === 0}
      >
        {t("save_preset")}
      </Button>
      <PresetDialog
        title={t("save_preset")}
        isOpen={open === "save"}
        onClose={() => setOpen("none")}
      >
        <SavePanel
          name={name}
          description={description}
          error={error}
          busy={busy}
          onName={setName}
          onDescription={setDescription}
          onCancel={() => setOpen("none")}
          onSave={handleSave}
        />
      </PresetDialog>
      <PresetDialog
        title={t("load_preset")}
        isOpen={open === "load"}
        onClose={() => setOpen("none")}
      >
        <LoadPanel
          presets={presets}
          error={error}
          busy={busy}
          onLoad={handleLoad}
          onDelete={setPendingDelete}
        />
      </PresetDialog>
      <ConfirmDeleteDialog
        open={pendingDelete !== null}
        title={t("preset_delete_title", { name: pendingDelete?.name ?? "" })}
        body={t("preset_delete_body", {
          steps: counts.steps(pendingDelete ? stepCount(pendingDelete) : 0),
        })}
        onConfirm={() => pendingDelete && void handleDelete(pendingDelete)}
        onCancel={() => setPendingDelete(null)}
      />
    </>
  );
}

interface PresetDialogProps {
  title: string;
  isOpen: boolean;
  onClose: () => void;
  children: ReactNode;
}

function PresetDialog({ title, isOpen, onClose, children }: PresetDialogProps) {
  const { t } = useTranslation("pipeline");
  return (
    <Dialog open={isOpen} onOpenChange={(next) => !next && onClose()}>
      <DialogContent closeLabel={t("common:close")}>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
        </DialogHeader>
        {children}
      </DialogContent>
    </Dialog>
  );
}

/** Number of steps (nodes) in a stored preset; 0 when the graph cannot be read. */
function stepCount(preset: PipelinePreset): number {
  try {
    return (JSON.parse(preset.graph_json) as DraftGraph).nodes.length;
  } catch {
    return 0;
  }
}

interface SavePanelProps {
  name: string;
  description: string;
  error: string | null;
  busy: boolean;
  onName: (value: string) => void;
  onDescription: (value: string) => void;
  onCancel: () => void;
  onSave: () => void;
}

function SavePanel(props: SavePanelProps) {
  const { t } = useTranslation("pipeline");
  return (
    <div className="space-y-3">
      <label className="k-field-block">
        <span className="k-label">{t("preset_name")}</span>
        <Input value={props.name} onChange={(e) => props.onName(e.target.value)} />
      </label>
      <label className="k-field-block">
        <span className="k-label">{t("preset_description")}</span>
        <Input value={props.description} onChange={(e) => props.onDescription(e.target.value)} />
      </label>
      {props.error && <p className="k-field-msg text-xs">{props.error}</p>}
      <DialogFooter>
        <Button variant="outline" onClick={props.onCancel} disabled={props.busy}>
          {t("common:cancel")}
        </Button>
        <Button onClick={props.onSave} disabled={props.busy}>
          {t("common:save")}
        </Button>
      </DialogFooter>
    </div>
  );
}

interface LoadPanelProps {
  presets: PipelinePreset[];
  error: string | null;
  busy: boolean;
  onLoad: (preset: PipelinePreset) => void;
  onDelete: (preset: PipelinePreset) => void;
}

function LoadPanel({ presets, error, busy, onLoad, onDelete }: LoadPanelProps) {
  const { t } = useTranslation("pipeline");
  return (
    <div className="max-h-96 space-y-1 overflow-y-auto">
      {presets.length === 0 ? (
        <p className="k-caption p-2">{t("preset_empty")}</p>
      ) : (
        presets.map((p) => (
          <div
            key={p.id}
            className="flex items-start justify-between gap-2 rounded p-2 hover:bg-[var(--color-surface-hover)]"
          >
            <div className="flex-1">
              <div className="text-sm font-medium">{p.name}</div>
              {p.description && <div className="k-caption">{p.description}</div>}
            </div>
            <div className="flex gap-1">
              <Button size="sm" variant="outline" onClick={() => onLoad(p)} disabled={busy}>
                {t("load_preset")}
              </Button>
              <Button size="sm" variant="ghost" onClick={() => onDelete(p)} disabled={busy}>
                {t("common:delete")}
              </Button>
            </div>
          </div>
        ))
      )}
      {error && <p className="k-field-msg px-2 text-xs">{error}</p>}
    </div>
  );
}
