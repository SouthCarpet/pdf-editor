// Plan 177 A6, controller calls 37 and 38: the parts of a flow, and the line
// that a new step gets.
import type { NodeKindKey } from "./nodeKinds";

interface Step {
  id: string;
  data: { kind: NodeKindKey };
}

interface Line {
  source: string;
  target: string;
}

/** The first step of each part of the flow. The lines, read without their
 * direction, join the steps of one part. Rust reads them in the same way
 * (`Pipeline::parts`). */
export function firstStepOfEachPart<S extends Step>(
  steps: readonly S[],
  lines: readonly Line[]
): S[] {
  let partOf = new Map(steps.map((step) => [step.id, step.id]));
  for (const { source, target } of lines) {
    const [one, other] = [partOf.get(source), partOf.get(target)];
    if (one === undefined || other === undefined) continue;
    partOf = new Map([...partOf].map(([id, part]) => [id, part === other ? one : part]));
  }
  const parts = steps.map((step) => partOf.get(step.id));
  return steps.filter((_, at) => parts.indexOf(parts[at]) === at);
}

/** The step that gives its line to a new step of this kind, or null. It is the
 * selected step. With none selected it is the only step whose output is free. */
export function sourceOfNewStep<S extends Step>(
  kind: NodeKindKey,
  steps: readonly S[],
  lines: readonly Line[],
  selectedId: string | null
): S | null {
  if (kind === "open_file") return null;
  const isFree = (step: S) =>
    step.data.kind !== "save" && !lines.some((line) => line.source === step.id);
  const selected = steps.find((step) => step.id === selectedId);
  const free = (selected ? [selected] : steps).filter(isFree);
  return free.length === 1 ? free[0] : null;
}
