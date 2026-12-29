import {
  Combine,
  Scissors,
  Edit3,
  Minimize2,
  FileOutput,
  FileInput,
  Crop,
  LayoutGrid,
  GitCompare,
  Unlock,
  Zap,
  FileText,
} from "lucide-react";
import type { ComponentType } from "react";

/** Where a tool works: in an open document, or on files that the user picks. */
export type ToolGroup = "document" | "files";

export interface ToolDef {
  id: string;
  i18nKey: string;
  route: string;
  icon: ComponentType<{ className?: string }>;
  group: ToolGroup;
}

/** The tools of Home, in the order of its two groups. */
export const TOOLS: readonly ToolDef[] = [
  { id: "edit",           i18nKey: "edit",           route: "/workspace/new?tool=edit",      icon: Edit3,      group: "document" },
  { id: "organize",       i18nKey: "organize",       route: "/workspace/new?tool=organize",  icon: LayoutGrid, group: "document" },
  { id: "crop",           i18nKey: "crop",           route: "/workspace/new?tool=crop",      icon: Crop,       group: "document" },
  { id: "compare",        i18nKey: "compare",        route: "/workspace/new?tool=compare",   icon: GitCompare, group: "document" },
  { id: "merge",          i18nKey: "merge",          route: "/tools/merge",                  icon: Combine,    group: "files" },
  { id: "split",          i18nKey: "split",          route: "/tools/split",                  icon: Scissors,   group: "files" },
  { id: "extract",        i18nKey: "extract",        route: "/tools/extract",                icon: FileText,   group: "files" },
  { id: "compress",       i18nKey: "compress",       route: "/tools/compress",               icon: Minimize2,  group: "files" },
  { id: "optimize",       i18nKey: "optimize",       route: "/tools/optimize",               icon: Zap,        group: "files" },
  { id: "convert_export", i18nKey: "convert_export", route: "/tools/convert/export",         icon: FileOutput, group: "files" },
  { id: "convert_import", i18nKey: "convert_import", route: "/tools/convert/import",         icon: FileInput,  group: "files" },
  { id: "unlock",         i18nKey: "unlock",         route: "/tools/unlock",                 icon: Unlock,     group: "files" },
];
