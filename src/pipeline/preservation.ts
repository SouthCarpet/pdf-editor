// Delta Y: frontend preservation contracts.
//
// Mirrors the matrix in `src-tauri/src/pipeline/preservation.rs` so the
// pipeline editor can compute edge warnings live as the user wires up
// nodes (before they click "Run"). The Rust executor runs the
// authoritative preflight at run time; this is just an instant UI
// signal.

import type { NodeKindKey, NodeKindPayload } from "./nodeKinds";

export type Artifact =
  | "text_layer"
  | "annotations"
  | "form_fields"
  | "bookmarks"
  | "embedded_fonts"
  | "pdfa_compliance"
  | "linearization";

const ALL_ARTIFACTS: Artifact[] = [
  "text_layer",
  "annotations",
  "form_fields",
  "bookmarks",
  "embedded_fonts",
  "pdfa_compliance",
  "linearization",
];

export interface PreservationContract {
  preserves: Set<Artifact>;
  may_strip: Set<Artifact>;
}

function s(...items: Artifact[]): Set<Artifact> {
  return new Set(items);
}

type OptimizeOptions = Extract<NodeKindPayload, { kind: "optimize" }>["options"];

function optimizeContract(options: OptimizeOptions): PreservationContract {
  const fieldsIntoPage = options.flatten_annotations && options.flatten_include_forms;
  const stays: Array<[Artifact, boolean]> = [
    ["text_layer", true],
    ["embedded_fonts", true],
    ["annotations", !options.flatten_annotations],
    ["form_fields", !options.remove_form_data && !fieldsIntoPage],
    ["bookmarks", true],
    ["linearization", options.linearize],
    ["pdfa_compliance", options.convert_pdfa !== null],
  ];
  const those = (kept: boolean) => stays.filter(([, stay]) => stay === kept);
  return {
    preserves: new Set(those(true).map(([artifact]) => artifact)),
    may_strip: new Set(those(false).map(([artifact]) => artifact)),
  };
}

export function preservationFor(payload: NodeKindPayload): PreservationContract {
  switch (payload.kind) {
    case "open_file":
      return {
        preserves: new Set(ALL_ARTIFACTS),
        may_strip: new Set(),
      };
    case "compress":
      return {
        preserves: s(
          "text_layer",
          "annotations",
          "form_fields",
          "bookmarks",
          "embedded_fonts",
        ),
        may_strip: s("pdfa_compliance", "linearization", "embedded_fonts"),
      };
    case "optimize":
      return optimizeContract(payload.options);
    case "unlock":
      return {
        preserves: s(
          "text_layer",
          "annotations",
          "form_fields",
          "bookmarks",
          "embedded_fonts",
          "pdfa_compliance",
        ),
        may_strip: s("linearization"),
      };
    case "convert":
      if (payload.options.format === "pdfa") {
        return {
          preserves: s(
            "text_layer",
            "annotations",
            "form_fields",
            "bookmarks",
            "embedded_fonts",
            "pdfa_compliance",
          ),
          may_strip: s("linearization"),
        };
      }
      return {
        preserves: new Set(),
        may_strip: new Set(ALL_ARTIFACTS),
      };
    case "convert_import":
      return { preserves: new Set(), may_strip: new Set() };
    case "merge":
      return {
        preserves: s("text_layer", "annotations", "form_fields", "embedded_fonts"),
        may_strip: s("bookmarks", "linearization", "pdfa_compliance"),
      };
    case "split":
      return {
        preserves: s(
          "text_layer",
          "annotations",
          "form_fields",
          "embedded_fonts",
          "bookmarks",
        ),
        may_strip: s("linearization", "pdfa_compliance"),
      };
    case "extract":
      return {
        preserves: s(
          "text_layer",
          "annotations",
          "form_fields",
          "embedded_fonts",
        ),
        may_strip: s("bookmarks", "linearization", "pdfa_compliance"),
      };
    case "organize_rotate":
    case "organize_delete":
    case "organize_reorder":
    case "organize_insert_blank":
      return {
        preserves: s(
          "text_layer",
          "annotations",
          "form_fields",
          "bookmarks",
          "embedded_fonts",
        ),
        may_strip: s("linearization", "pdfa_compliance"),
      };
    case "crop":
      return {
        preserves: s(
          "text_layer",
          "annotations",
          "form_fields",
          "bookmarks",
          "embedded_fonts",
        ),
        may_strip: s("linearization", "pdfa_compliance"),
      };
    case "ocr":
      return {
        preserves: s(
          "text_layer",
          "annotations",
          "form_fields",
          "bookmarks",
          "embedded_fonts",
        ),
        may_strip: s("pdfa_compliance", "linearization"),
      };
    case "watermark":
      return {
        preserves: s("text_layer", "annotations", "form_fields", "bookmarks"),
        may_strip: s("embedded_fonts", "pdfa_compliance", "linearization"),
      };
    case "save":
      return {
        preserves: new Set(ALL_ARTIFACTS),
        may_strip: new Set(),
      };
  }
}

/** What `to` can remove of the things that `from` keeps. */
export function lostArtifacts(from: NodeKindPayload, to: NodeKindPayload): Artifact[] {
  const removes = preservationFor(to).may_strip;
  return [...preservationFor(from).preserves].filter((artifact) => removes.has(artifact));
}

export interface EdgeWarning {
  from: string;
  to: string;
  artifacts: Artifact[];
}

/** Compute edge-level Delta Y warnings for a draft pipeline. */
export function computeEdgeWarnings(
  nodes: Array<{ id: string; config: NodeKindPayload }>,
  edges: Array<{ source: string; target: string }>,
): EdgeWarning[] {
  const byId = new Map(nodes.map((n) => [n.id, n.config]));
  const out: EdgeWarning[] = [];
  for (const e of edges) {
    const from = byId.get(e.source);
    const to = byId.get(e.target);
    if (!from || !to) continue;
    const conflict = lostArtifacts(from, to);
    if (conflict.length > 0) {
      out.push({ from: e.source, to: e.target, artifacts: conflict });
    }
  }
  return out;
}

// Convenience: used in PipelinePresetBar to remind the user a Save node
// is missing if they ever export a preset that ends without one.
export function lastNodeKind(
  nodes: Array<{ id: string; config: NodeKindPayload }>,
  edges: Array<{ source: string; target: string }>,
): NodeKindKey | null {
  const targets = new Set(edges.map((e) => e.target));
  // The terminal nodes are those that are NOT a source.
  const sources = new Set(edges.map((e) => e.source));
  const terminals = nodes.filter((n) => !sources.has(n.id));
  if (terminals.length === 0) return null;
  // Prefer one that has incoming edges (real endpoint).
  const real = terminals.find((n) => targets.has(n.id));
  return (real ?? terminals[0]).config.kind;
}
