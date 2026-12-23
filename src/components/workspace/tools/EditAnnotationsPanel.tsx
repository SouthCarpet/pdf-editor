// Phase 12 Task 67: Edit Tier 2 (annotations) panel, Delta U.
//
// Mode-aware options panel: each annotation kind exposes a tailored set of
// controls (color, width, opacity, font, alignment, ...). The user
// configures the active mode, then clicks "Add at center of page". This
// avoids the more involved Konva drag-create flow while still producing
// real `/Annot` dictionaries through `apply_annotations_cmd`. The drag-
// create flow is wired in Phase 17 polish.
//
// Note (Stamp): the backend now embeds the supplied image as a real `/AP /N`
// appearance stream when the path resolves; if reading the file fails we
// fall back to the legacy "Approved" placeholder stamp.
import { useMemo, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { ColorPicker } from "@/components/ui/color-picker";
import type { Annotation, BorderStyle, LineEnd, NoteIcon, TextStyle } from "@/bindings";
import { useAutosave } from "@/hooks/useAutosave";
import { NO_ANNOTATIONS, useAnnotations, type AnnotationMode } from "@/stores/annotationsStore";
import { useWorkspace } from "@/stores/workspaceStore";
import { saveDocument, saveFailureText } from "@/lib/documentSave";
import { cn } from "@/lib/utils";
import { FontPicker } from "@/components/ui/font-picker";

interface Props {
  docPath: string;
  pageWidth: number;
  pageHeight: number;
}

const MODES: AnnotationMode[] = [
  "highlight",
  "note",
  "square",
  "circle",
  "line",
  "freetext",
  "stamp",
  "ink",
];

// Both name tables are built at each draw, so a change of the language changes
// them at once. The ids stay as they are in the file and in the store.
function modeNames(t: TFunction): Record<AnnotationMode, string> {
  return {
    highlight: t("workspace:annotations.highlight"),
    note: t("workspace:annotations.note"),
    square: t("workspace:annotations.square"),
    circle: t("workspace:annotations.circle"),
    line: t("workspace:annotations.line"),
    freetext: t("workspace:annotations.freetext"),
    stamp: t("workspace:annotations.stamp"),
    ink: t("workspace:annotations.ink"),
  };
}

/** The name of an annotation of the list, by the type that the file holds. */
function listNames(t: TFunction): Record<Annotation["type"], string> {
  const { freetext, ...modes } = modeNames(t);
  return { ...modes, free_text: freetext, form_field: t("workspace:annotations.form_field") };
}

function optionNames(t: TFunction): Record<NoteIcon | BorderStyle | LineEnd, string> {
  return {
    comment: t("workspace:annotations.options.comment"),
    check: t("workspace:annotations.options.check"),
    cross: t("workspace:annotations.options.cross"),
    key: t("workspace:annotations.options.key"),
    note: t("workspace:annotations.options.note"),
    insert: t("workspace:annotations.options.insert"),
    solid: t("workspace:annotations.options.solid"),
    dashed: t("workspace:annotations.options.dashed"),
    dotted: t("workspace:annotations.options.dotted"),
    none: t("workspace:annotations.options.none"),
    open_arrow: t("workspace:annotations.options.open_arrow"),
    closed_arrow: t("workspace:annotations.options.closed_arrow"),
    diamond: t("workspace:annotations.options.diamond"),
    square: t("workspace:annotations.options.square"),
    circle: t("workspace:annotations.options.circle"),
  };
}

interface ModeConfig {
  // Shared
  color: string;
  fillColor: string;
  strokeWidth: number;
  opacity: number;
  // Note
  noteIcon: NoteIcon;
  // Border style for square / circle / line
  borderStyle: BorderStyle;
  // Line
  lineStartEnd: LineEnd;
  lineEndEnd: LineEnd;
  // FreeText (Delta U full TextStyle)
  textStyle: TextStyle;
  freetextContents: string;
  // Stamp
  stampImagePath: string | null;
  stampRotation: number;
  stampScale: number;
}

function defaultTextStyle(): TextStyle {
  return {
    font_family: "Helvetica",
    font_postscript_name: "Helvetica",
    size_pt: 12,
    bold: false,
    italic: false,
    underline: false,
    strikethrough: false,
    color: [0, 0, 0],
    background: null,
    align: "left",
    vertical_align: "top",
    letter_spacing: 0,
    line_height_multiplier: 1.2,
  };
}

function defaultConfig(t: TFunction): ModeConfig {
  return {
    color: "#fff200",
    fillColor: "transparent",
    strokeWidth: 2,
    opacity: 0.5,
    noteIcon: "comment",
    borderStyle: "solid",
    lineStartEnd: "none",
    lineEndEnd: "open_arrow",
    textStyle: defaultTextStyle(),
    freetextContents: t("workspace:annotations.sample_text"),
    stampImagePath: null,
    stampRotation: 0,
    stampScale: 1,
  };
}

export function EditAnnotationsPanel({ docPath, pageWidth, pageHeight }: Props) {
  const { t } = useTranslation("common");
  const mode = useAnnotations((s) => s.mode);
  const setMode = useAnnotations((s) => s.setMode);
  const annotations = useAnnotations((s) => s.byDoc[docPath] ?? NO_ANNOTATIONS);
  const addAnnotation = useAnnotations((s) => s.add);
  const removeAnnotation = useAnnotations((s) => s.remove);
  const clearAll = useAnnotations((s) => s.clear);
  const activePage = useWorkspace((s) => s.activePage);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [cfg, setCfg] = useState<ModeConfig>(() => defaultConfig(t));
  const [lastMode, setLastMode] = useState<AnnotationMode>(mode);

  // Reset config on mode switch to a sensible default for that mode -
  // derived inline (not in an effect) to keep eslint
  // react-hooks/set-state-in-effect happy and avoid cascading renders.
  if (mode !== lastMode) {
    setLastMode(mode);
    setCfg((prev) => ({
      ...prev,
      color: mode === "highlight" ? "#fff200" : mode === "note" ? "#ffcc33" : prev.color,
      strokeWidth: mode === "ink" ? 3 : mode === "highlight" ? 1 : prev.strokeWidth,
      opacity: mode === "highlight" ? 0.5 : 1,
    }));
  }

  // Autosave the in-progress annotation set.
  useAutosave(docPath, { tool: "annotations", annotations }, 5000);

  // Compute a default rectangle in PDF points centered on the current page
  // (we use the rendered page size as a proxy; the bbox lives in document
  // coordinates so the user can re-position from a viewer afterwards).
  const defaultRect = useMemo<[number, number, number, number]>(() => {
    const w = Math.max(pageWidth, 200);
    const h = Math.max(pageHeight, 200);
    const cx = w / 2;
    const cy = h / 2;
    const dx = 120;
    const dy = 40;
    return [cx - dx / 2, cy - dy / 2, cx + dx / 2, cy + dy / 2];
  }, [pageWidth, pageHeight]);

  function buildAnnotation(): Annotation | null {
    const c3 = hexToRgb(cfg.color);
    const fc4 = annotationFill(cfg.fillColor);
    switch (mode) {
      case "highlight": {
        const r = defaultRect;
        const quad: [number, number, number, number, number, number, number, number] = [
          r[0],
          r[3],
          r[2],
          r[3],
          r[0],
          r[1],
          r[2],
          r[1],
        ];
        return {
          type: "highlight",
          page: activePage,
          quads: [quad],
          color: c3,
          opacity: cfg.opacity,
        };
      }
      case "note":
        return {
          type: "note",
          page: activePage,
          x: defaultRect[0],
          y: defaultRect[1],
          contents: cfg.freetextContents || t("workspace:annotations.note"),
          icon: cfg.noteIcon,
          color: c3,
        };
      case "square":
        return {
          type: "square",
          page: activePage,
          rect: defaultRect,
          border_color: c3,
          border_width: cfg.strokeWidth,
          border_style: cfg.borderStyle,
          fill_color: fc4,
          corner_radius: 0,
        };
      case "circle":
        return {
          type: "circle",
          page: activePage,
          rect: defaultRect,
          border_color: c3,
          border_width: cfg.strokeWidth,
          border_style: cfg.borderStyle,
          fill_color: fc4,
        };
      case "line":
        return {
          type: "line",
          page: activePage,
          from: [defaultRect[0], defaultRect[1]],
          to: [defaultRect[2], defaultRect[3]],
          color: c3,
          width: cfg.strokeWidth,
          style: cfg.borderStyle,
          arrow_start: cfg.lineStartEnd,
          arrow_end: cfg.lineEndEnd,
        };
      case "freetext":
        return {
          type: "free_text",
          page: activePage,
          rect: defaultRect,
          contents: cfg.freetextContents,
          style: { ...cfg.textStyle, color: c3 },
          background_fill: fc4,
          border_color: c3,
          border_width: cfg.strokeWidth,
          auto_resize: true,
        };
      case "stamp":
        return buildStamp();
      case "ink": {
        const r = defaultRect;
        // Default ink stroke: a straight diagonal across the bbox so users
        // see a visible mark; replace via Konva drag-create later.
        return {
          type: "ink",
          page: activePage,
          lines: [
            [
              [r[0], r[1]],
              [r[2], r[3]],
            ],
          ],
          color: c3,
          width: cfg.strokeWidth,
          opacity: cfg.opacity,
          smoothing: true,
        };
      }
    }
  }

  function buildStamp(): Annotation | null {
    if (!cfg.stampImagePath) { setErr(t("workspace:annotations.pick_image_first")); return null; }
    return {
      type: "stamp",
      page: activePage,
      rect: defaultRect,
      image_path: cfg.stampImagePath,
      scale: cfg.stampScale,
      rotation: cfg.stampRotation,
      opacity: cfg.opacity,
    };
  }

  function onAdd() {
    setErr(null);
    const a = buildAnnotation();
    if (a) addAnnotation(docPath, a);
  }

  async function onPickStampImage() {
    const picked = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: t("file_types.image"), extensions: ["png", "jpg", "jpeg", "bmp", "tiff"] }],
    });
    if (typeof picked === "string") {
      setCfg((c) => ({ ...c, stampImagePath: picked }));
    }
  }

  async function onSave() {
    if (annotations.length === 0) return;
    setBusy(true);
    setErr(null);
    try {
      // Plan 060 task T1 (R2): the same shared save flow the global
      // toolbar and the Forms panel use, so a save here also clears the
      // pending annotations and marks the document clean.
      const result = await saveDocument(docPath);
      if (result.outcome === "failed") setErr(saveFailureText(result.error));
    } finally {
      setBusy(false);
    }
  }

  const names = modeNames(t);
  const typeNames = listNames(t);

  return (
    <div className="space-y-3">
      <h3 className="text-sm font-medium">
        {t("tools.edit")}: {t("workspace:tools.edit_annotations")}
      </h3>
      <p className="text-xs text-[var(--color-text-muted)]">
        {t("workspace:annotations.intro")}
      </p>
      <div className="flex flex-wrap gap-1">
        {MODES.map((m) => (
          <button
            key={m}
            onClick={() => setMode(m)}
            className={cn(
              "rounded border px-2 py-1 text-xs",
              mode === m
                ? "border-[var(--color-focus)] bg-[var(--color-accent-soft)] text-[var(--color-accent-soft-foreground)]"
                : "border-[var(--color-border)] hover:bg-[var(--color-surface-hover)]"
            )}
          >
            {names[m]}
          </button>
        ))}
      </div>

      <ModeOptions mode={mode} cfg={cfg} setCfg={setCfg} onPickStampImage={onPickStampImage} />

      <Button onClick={onAdd} className="w-full">
        {t("workspace:annotations.add_to_page", { page: activePage + 1 })}
      </Button>

      <div className="max-h-[200px] space-y-1 overflow-auto text-xs">
        {annotations.length === 0 ? (
          <p className="text-[var(--color-text-muted)]">{t("workspace:annotations.none")}</p>
        ) : (
          annotations.map((a) => (
            <div
              key={a.__clientId}
              className="flex items-center justify-between rounded border px-2 py-1"
            >
              <span className="truncate">
                {t("workspace:annotations.item", {
                  type: typeNames[a.type],
                  page: a.page + 1,
                })}
              </span>
              <button
                onClick={() => removeAnnotation(docPath, a.__clientId)}
                className="text-[var(--color-danger)] hover:underline"
                aria-label={t("remove")}
              >
                ×
              </button>
            </div>
          ))
        )}
      </div>
      <div className="flex gap-2">
        <Button variant="outline" onClick={() => clearAll(docPath)}>
          {t("workspace:annotations.clear")}
        </Button>
        <Button disabled={busy || annotations.length === 0} onClick={onSave}>
          {busy ? t("workspace:annotations.saving") : t("workspace:annotations.apply", { number: annotations.length })}
        </Button>
      </div>
      {err && <p className="text-xs text-[var(--color-danger)]">{err}</p>}
    </div>
  );
}

function ModeOptions({
  mode,
  cfg,
  setCfg,
  onPickStampImage,
}: {
  mode: AnnotationMode;
  cfg: ModeConfig;
  setCfg: React.Dispatch<React.SetStateAction<ModeConfig>>;
  onPickStampImage: () => void;
}) {
  const { t } = useTranslation("workspace");
  const toolKey = `annotation.${mode}`;
  return (
    <div className="space-y-2 border-t border-[var(--color-border)] py-[var(--space-2)]">
      {mode === "highlight" && (
        <>
          <ColorPicker
            label={t("workspace:annotations.color")}
            toolKey={toolKey}
            value={cfg.color}
            onChange={(c) => setCfg((s) => ({ ...s, color: c }))}
          />
          <SliderRow
            label={t("workspace:annotations.opacity")}
            value={cfg.opacity}
            min={0.1}
            max={1}
            step={0.05}
            display={`${Math.round(cfg.opacity * 100)}%`}
            onChange={(v) => setCfg((s) => ({ ...s, opacity: v }))}
          />
        </>
      )}
      {mode === "note" && (
        <>
          <ColorPicker
            label={t("workspace:annotations.color")}
            toolKey={toolKey}
            value={cfg.color}
            onChange={(c) => setCfg((s) => ({ ...s, color: c }))}
          />
          <SelectRow
            label={t("workspace:annotations.icon")}
            value={cfg.noteIcon}
            options={["comment", "check", "cross", "key", "note", "insert"]}
            onChange={(v) => setCfg((s) => ({ ...s, noteIcon: v as NoteIcon }))}
          />
          <TextRow
            label={t("workspace:annotations.contents")}
            value={cfg.freetextContents}
            onChange={(v) => setCfg((s) => ({ ...s, freetextContents: v }))}
          />
        </>
      )}
      {isBoxMode(mode) && (
        <>
          <ColorPicker
            label={t("workspace:annotations.border")}
            toolKey={toolKey}
            value={cfg.color}
            onChange={(c) => setCfg((s) => ({ ...s, color: c }))}
          />
          <ColorPicker
            label={t("workspace:annotations.fill_color")}
            toolKey={`${toolKey}.fill`}
            allowTransparent
            value={cfg.fillColor}
            onChange={(c) => setCfg((s) => ({ ...s, fillColor: c }))}
          />
          <SliderRow
            label={t("workspace:annotations.border_width")}
            value={cfg.strokeWidth}
            min={0}
            max={10}
            step={0.5}
            display={`${cfg.strokeWidth} pt`}
            onChange={(v) => setCfg((s) => ({ ...s, strokeWidth: v }))}
          />
          <SelectRow
            label={t("workspace:annotations.border_style")}
            value={cfg.borderStyle}
            options={["solid", "dashed", "dotted"]}
            onChange={(v) => setCfg((s) => ({ ...s, borderStyle: v as BorderStyle }))}
          />
        </>
      )}
      {mode === "line" && (
        <>
          <ColorPicker
            label={t("workspace:annotations.color")}
            toolKey={toolKey}
            value={cfg.color}
            onChange={(c) => setCfg((s) => ({ ...s, color: c }))}
          />
          <SliderRow
            label={t("workspace:annotations.stroke_width")}
            value={cfg.strokeWidth}
            min={0}
            max={10}
            step={0.5}
            display={`${cfg.strokeWidth} pt`}
            onChange={(v) => setCfg((s) => ({ ...s, strokeWidth: v }))}
          />
          <SelectRow
            label={t("workspace:annotations.style")}
            value={cfg.borderStyle}
            options={["solid", "dashed", "dotted"]}
            onChange={(v) => setCfg((s) => ({ ...s, borderStyle: v as BorderStyle }))}
          />
          <SelectRow
            label={t("workspace:annotations.line_start")}
            value={cfg.lineStartEnd}
            options={["none", "open_arrow", "closed_arrow", "diamond", "square", "circle"]}
            onChange={(v) => setCfg((s) => ({ ...s, lineStartEnd: v as LineEnd }))}
          />
          <SelectRow
            label={t("workspace:annotations.line_end")}
            value={cfg.lineEndEnd}
            options={["none", "open_arrow", "closed_arrow", "diamond", "square", "circle"]}
            onChange={(v) => setCfg((s) => ({ ...s, lineEndEnd: v as LineEnd }))}
          />
        </>
      )}
      {mode === "freetext" && (
        <>
          <TextRow
            label={t("workspace:annotations.contents")}
            value={cfg.freetextContents}
            onChange={(v) => setCfg((s) => ({ ...s, freetextContents: v }))}
          />
          <ColorPicker
            label={t("workspace:annotations.text")}
            toolKey={toolKey}
            value={cfg.color}
            onChange={(c) => setCfg((s) => ({ ...s, color: c }))}
          />
          <ColorPicker
            label={t("workspace:annotations.background")}
            toolKey={`${toolKey}.bg`}
            allowTransparent
            value={cfg.fillColor}
            onChange={(c) => setCfg((s) => ({ ...s, fillColor: c }))}
          />
          <FontPicker
            value={{
              font_family: cfg.textStyle.font_family,
              font_postscript_name: cfg.textStyle.font_postscript_name,
              size_pt: cfg.textStyle.size_pt ?? 12,
              bold: cfg.textStyle.bold,
              italic: cfg.textStyle.italic,
              underline: cfg.textStyle.underline,
              strikethrough: cfg.textStyle.strikethrough,
              align: cfg.textStyle.align,
            }}
            onChange={(v) =>
              setCfg((s) => ({
                ...s,
                textStyle: { ...s.textStyle, ...v },
              }))
            }
          />
        </>
      )}
      {mode === "stamp" && (
        <>
          <div className="flex items-center justify-between gap-2 text-xs">
            <span className="truncate text-[var(--color-text-muted)]">
              {cfg.stampImagePath ?? t("workspace:annotations.no_image")}
            </span>
            <Button variant="outline" onClick={onPickStampImage}>
              {t("workspace:annotations.pick")}
            </Button>
          </div>
          <SliderRow
            label={t("workspace:annotations.scale")}
            value={cfg.stampScale}
            min={0.1}
            max={3}
            step={0.1}
            display={`${Math.round(cfg.stampScale * 100)}%`}
            onChange={(v) => setCfg((s) => ({ ...s, stampScale: v }))}
          />
          <SliderRow
            label={t("workspace:annotations.rotation")}
            value={cfg.stampRotation}
            min={-180}
            max={180}
            step={5}
            display={`${cfg.stampRotation}°`}
            onChange={(v) => setCfg((s) => ({ ...s, stampRotation: v }))}
          />
          <SliderRow
            label={t("workspace:annotations.opacity")}
            value={cfg.opacity}
            min={0.1}
            max={1}
            step={0.05}
            display={`${Math.round(cfg.opacity * 100)}%`}
            onChange={(v) => setCfg((s) => ({ ...s, opacity: v }))}
          />
        </>
      )}
      {mode === "ink" && (
        <>
          <ColorPicker
            label={t("workspace:annotations.color")}
            toolKey={toolKey}
            value={cfg.color}
            onChange={(c) => setCfg((s) => ({ ...s, color: c }))}
          />
          <SliderRow
            label={t("workspace:annotations.brush")}
            value={cfg.strokeWidth}
            min={1}
            max={20}
            step={1}
            display={`${cfg.strokeWidth} pt`}
            onChange={(v) => setCfg((s) => ({ ...s, strokeWidth: v }))}
          />
          <SliderRow
            label={t("workspace:annotations.opacity")}
            value={cfg.opacity}
            min={0.1}
            max={1}
            step={0.05}
            display={`${Math.round(cfg.opacity * 100)}%`}
            onChange={(v) => setCfg((s) => ({ ...s, opacity: v }))}
          />
        </>
      )}
    </div>
  );
}

function SliderRow({
  label,
  value,
  min,
  max,
  step,
  display,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  display: string;
  onChange: (v: number) => void;
}) {
  return (
    <div className="flex items-center gap-2 text-xs">
      <span className="w-20 shrink-0 text-[var(--color-text-muted)]">{label}</span>
      <Slider
        value={[value]}
        min={min}
        max={max}
        step={step}
        onValueChange={(v) => onChange(v[0])}
        className="flex-1"
      />
      <span className="w-12 shrink-0 text-right tabular-nums">{display}</span>
    </div>
  );
}

function SelectRow({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: (NoteIcon | BorderStyle | LineEnd)[];
  onChange: (v: string) => void;
}) {
  const { t } = useTranslation("workspace");
  const names = optionNames(t);
  return (
    <label className="flex items-center gap-2 text-xs">
      <span className="w-20 shrink-0 text-[var(--color-text-muted)]">{label}</span>
      <span className="k-select-wrap min-w-0 flex-1">
        <select
          value={value}
          onChange={(e) => onChange(e.target.value)}
          className="k-select min-w-0 w-full"
        >
          {options.map((o) => (
            <option key={o} value={o}>
              {names[o]}
            </option>
          ))}
        </select>
      </span>
    </label>
  );
}

function TextRow({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
}) {
  return (
    <label className="flex items-center gap-2 text-xs">
      <span className="w-20 shrink-0 text-[var(--color-text-muted)]">{label}</span>
      <input
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        className="k-input min-w-0 w-full"
      />
    </label>
  );
}

// "#rrggbb[aa]" → [r, g, b] in 0..1.
function hexToRgb(hex: string): [number, number, number] {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(hex.replace(/^#/, ""));
  if (!m) return [0, 0, 0];
  return [parseInt(m[1], 16) / 255, parseInt(m[2], 16) / 255, parseInt(m[3], 16) / 255];
}

// "#rrggbbaa" → [r, g, b, a]; missing alpha defaults to 1.
function hexToRgba(hex: string): [number, number, number, number] {
  const clean = hex.replace(/^#/, "");
  const r = parseInt(clean.slice(0, 2), 16) / 255;
  const g = parseInt(clean.slice(2, 4), 16) / 255;
  const b = parseInt(clean.slice(4, 6), 16) / 255;
  const a = clean.length >= 8 ? parseInt(clean.slice(6, 8), 16) / 255 : 1;
  return [r, g, b, a];
}


function annotationFill(color: string) {
  return color === "transparent" ? null : hexToRgba(color);
}

function isBoxMode(mode: AnnotationMode): boolean {
  return mode === "square" || mode === "circle";
}
