import type { Annotation, TextStyle } from "@/bindings";
import { currentGesture } from "@/lib/gesture";
import type { ClientAnnotation, NewAnnotation } from "./annotationsStore";
import { historyStore, type DocumentHistory, type HistoryEntry } from "./historyStore";
import { isShape, shapeBox } from "@/components/workspace/pendingShapeGeometry";

export type EditableAnnotationPatch = Partial<Annotation>;

export const TEXT_EDIT_COALESCE_MS = 800;

export interface AnnotationHistoryActions {
  add: (docPath: string, annotation: NewAnnotation) => string;
  update: (
    docPath: string,
    clientId: string,
    patch: EditableAnnotationPatch,
  ) => void;
  remove: (docPath: string, clientId: string) => void;
  replace: (docPath: string, list: ClientAnnotation[]) => void;
  clear: (docPath: string) => void;
}

interface AnnotationAdapter {
  get: (docPath: string) => ClientAnnotation[];
  set: (docPath: string, list: ClientAnnotation[]) => void;
  createClientId: () => string;
  now?: () => number;
}

interface FilledFieldLink {
  mark: () => void;
  unmark: () => void;
}

/** Changes that are one step of Undo together. */
interface EditBurst {
  clientId: string;
  /** What changes: the text, or one value of the style. */
  subject: string;
  /** The press of the pointer that makes the changes, if there is one. */
  gesture: symbol | null;
  entry: HistoryEntry;
  editedAt: number;
  historyVersion: number;
}

type EditId = Pick<EditBurst, "clientId" | "subject" | "gesture" | "editedAt">;

function isSameEdit(burst: EditBurst, edit: EditId): boolean {
  if (burst.clientId !== edit.clientId || burst.subject !== edit.subject) return false;
  if (burst.gesture !== edit.gesture) return false;
  // One press is one step for as long as it takes.
  return edit.gesture !== null || edit.editedAt - burst.editedAt <= TEXT_EDIT_COALESCE_MS;
}

function canCoalesce(
  burst: EditBurst | undefined,
  edit: EditId,
  current: DocumentHistory | undefined,
): burst is EditBurst {
  return burst !== undefined &&
    isSameEdit(burst, edit) &&
    current?.version === burst.historyVersion &&
    current.undo.at(-1) === burst.entry &&
    current.redo.length === 0;
}

/** The style values that change in many small steps: a drag over the wheel,
 * or quick presses of plus. A font or Bold is a step of its own. */
const GRADUAL_STYLE_KEYS: readonly (keyof TextStyle)[] = ["color", "size_pt"];

/** What an update changes, when it can join the step before it. */
function burstSubject(
  before: Annotation,
  patch: EditableAnnotationPatch,
  label: string,
): string | null {
  if (label === "text") return label;
  if (label !== "style" || before.type !== "free_text" || !("style" in patch)) return null;
  const { style } = patch as { style: TextStyle };
  const changed = (Object.keys(style) as (keyof TextStyle)[]).filter(
    (key) => String(style[key]) !== String(before.style[key]),
  );
  const [key] = changed;
  return changed.length === 1 && GRADUAL_STYLE_KEYS.includes(key) ? key : null;
}

/** The keys that hold a colour, in an item and in its text style. */
const COLOR_KEYS: ReadonlySet<string> = new Set([
  "color",
  "background",
  "background_fill",
  "border_color",
  "fill_color",
]);

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/** Two colours are the same when their HEX is the same: the wheel and the
 * quick colours give 8-bit values. All other values are compared exactly. */
function isSameValue(before: unknown, after: unknown, isColor: boolean): boolean {
  if (before === after) return true;
  if (typeof before === "number" && typeof after === "number") {
    return isColor && Math.round(before * 255) === Math.round(after * 255);
  }
  if (!isRecord(before) || !isRecord(after)) return false;
  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  return [...keys].every((key) => isSameValue(before[key], after[key], isColor || COLOR_KEYS.has(key)));
}

const filledFieldLinks = new Map<string, FilledFieldLink>();

function linkKey(docPath: string, clientId: string): string {
  return `${docPath}\u0000${clientId}`;
}

export function linkAnnotationToFilledField(
  docPath: string,
  clientId: string,
  link: FilledFieldLink,
): void {
  filledFieldLinks.set(linkKey(docPath, clientId), link);
}

export function clearAnnotationFieldLinks(docPath: string): void {
  const prefix = `${docPath}\u0000`;
  for (const key of filledFieldLinks.keys()) {
    if (key.startsWith(prefix)) filledFieldLinks.delete(key);
  }
}

function syncFilledFields(
  docPath: string,
  before: readonly ClientAnnotation[],
  after: readonly ClientAnnotation[],
): void {
  const beforeIds = new Set(before.map((annotation) => annotation.__clientId));
  const afterIds = new Set(after.map((annotation) => annotation.__clientId));
  for (const clientId of beforeIds) {
    if (!afterIds.has(clientId)) filledFieldLinks.get(linkKey(docPath, clientId))?.unmark();
  }
  for (const clientId of afterIds) {
    if (!beforeIds.has(clientId)) filledFieldLinks.get(linkKey(docPath, clientId))?.mark();
  }
}

/** Points and pixels are converted in both directions, so the size after a
 * move is not the same to the last digit. */
const SAME_SIZE_PT = 0.01;

function hasSameSize(before: Annotation, after: Annotation): boolean {
  const [x0, y0, x1, y1] = boxOf(before);
  const [nextX0, nextY0, nextX1, nextY1] = boxOf(after);
  return (
    Math.abs(x1 - x0 - (nextX1 - nextX0)) < SAME_SIZE_PT &&
    Math.abs(y1 - y0 - (nextY1 - nextY0)) < SAME_SIZE_PT
  );
}

function boxOf(annotation: Annotation): number[] {
  if (isShape(annotation)) return shapeBox(annotation) ?? [0, 0, 0, 0];
  return annotation.rect.map((side) => side ?? 0);
}

function updateKind(
  before: Annotation,
  patch: EditableAnnotationPatch,
): string {
  const hasRect = "rect" in patch && patch.rect !== undefined;
  if ("contents" in patch && patch.contents !== undefined && !("style" in patch) && !hasRect) {
    return "text";
  }
  if ("style" in patch && patch.style !== undefined) return "style";
  // Only the place of a new shape changes on the page.
  if (!hasRect && !isShape(before)) return "edit";
  return hasSameSize(before, { ...before, ...patch } as Annotation) ? "move" : "resize";
}

export function createAnnotationHistoryActions(
  adapter: AnnotationAdapter,
): AnnotationHistoryActions {
  const bursts = new Map<string, EditBurst>();
  const now = adapter.now ?? (() => Date.now());

  function apply(docPath: string, list: ClientAnnotation[]): void {
    const before = adapter.get(docPath);
    adapter.set(docPath, list);
    syncFilledFields(docPath, before, list);
  }

  function pushTransition(
    docPath: string,
    label: string,
    before: ClientAnnotation[],
    after: ClientAnnotation[],
  ): HistoryEntry {
    const entry: HistoryEntry = {
      label,
      undo: () => apply(docPath, before),
      redo: () => apply(docPath, after),
    };
    historyStore.getState().push(docPath, entry);
    return entry;
  }

  return {
    add: (docPath, annotation) => {
      const before = adapter.get(docPath);
      const clientId = adapter.createClientId();
      const after = [
        ...before,
        { ...annotation, __clientId: clientId } as ClientAnnotation,
      ];
      apply(docPath, after);
      pushTransition(docPath, "add", before, after);
      bursts.delete(docPath);
      return clientId;
    },
    update: (docPath, clientId, patch) => {
      const before = adapter.get(docPath);
      const annotation = before.find((candidate) => candidate.__clientId === clientId);
      if (annotation === undefined) return;
      // A gesture with no change is no step, and Redo stays.
      if (isSameValue(annotation, { ...annotation, ...patch }, false)) return;
      const after = before.map((candidate) =>
        candidate.__clientId === clientId
          ? ({ ...candidate, ...patch } as ClientAnnotation)
          : candidate,
      );
      const label = updateKind(annotation, patch);
      apply(docPath, after);

      const subject = burstSubject(annotation, patch, label);
      if (subject === null) {
        pushTransition(docPath, label, before, after);
        bursts.delete(docPath);
        return;
      }
      const edit = { clientId, subject, gesture: currentGesture(), editedAt: now() };
      const burst = bursts.get(docPath);
      if (canCoalesce(burst, edit, historyStore.getState().byDoc[docPath])) {
        burst.entry.redo = () => apply(docPath, after);
        burst.editedAt = edit.editedAt;
        return;
      }
      const entry = pushTransition(docPath, label, before, after);
      const historyVersion = historyStore.getState().byDoc[docPath]?.version ?? 0;
      bursts.set(docPath, { ...edit, entry, historyVersion });
    },
    remove: (docPath, clientId) => {
      const before = adapter.get(docPath);
      const target = before.find((annotation) => annotation.__clientId === clientId);
      if (!target || target.__deleted) return;
      const after = target.type === "form_field" && target.__replaces !== undefined
        ? before.map((annotation) => annotation === target ? { ...annotation, __deleted: true } : annotation)
        : before.filter((annotation) => annotation.__clientId !== clientId);
      apply(docPath, after);
      pushTransition(docPath, "delete", before, after);
      bursts.delete(docPath);
    },
    replace: (docPath, list) => {
      const before = adapter.get(docPath);
      apply(docPath, list);
      pushTransition(docPath, "edit", before, list);
      bursts.delete(docPath);
    },
    clear: (docPath) => {
      const before = adapter.get(docPath);
      if (before.length === 0) return;
      apply(docPath, []);
      pushTransition(docPath, "delete", before, []);
      bursts.delete(docPath);
    },
  };
}
