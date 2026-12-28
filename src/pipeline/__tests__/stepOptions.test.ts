// Plan 177 A6, controller call 28: what a form shows, the run gets. The Rust
// test `no_option_is_shown_that_the_run_ignores` starts at the fields that
// arrive; this one starts at the values of the form.
import { describe, expect, it } from "vitest";
import { NODE_KINDS, payloadToRust, type NodeKindPayload } from "../nodeKinds";

type Path = Array<string | number>;

/** The path of each single value in `value`; an empty list is one value. */
function leaves(value: unknown, path: Path = []): Path[] {
  if (typeof value !== "object" || value === null) return [path];
  if (Array.isArray(value) && value.length === 0) return [path];
  return Object.entries(value).flatMap(([key, inner]) => leaves(inner, [...path, key]));
}

/** Another value of the same type. A list of pages gets a list that is right. */
function other(value: unknown): unknown {
  if (typeof value === "boolean") return !value;
  if (typeof value === "number") return value + 1;
  if (Array.isArray(value)) return [...value, "title"];
  return value === "" ? "2" : `${String(value)}2`;
}

function changed(payload: NodeKindPayload, path: Path): NodeKindPayload {
  const copy = structuredClone(payload) as unknown as Record<string, unknown>;
  // The text of a page choice counts only for "Selected pages".
  const holder = path.slice(0, -1).reduce<Record<string, unknown>>(
    (at, key) => at[key] as Record<string, unknown>,
    copy,
  );
  if ("which" in holder) holder.which = "range";
  holder[path.at(-1)!] = other(holder[path.at(-1)!]);
  return copy as unknown as NodeKindPayload;
}

const VALUES = NODE_KINDS.flatMap((kind) => {
  const payload = kind.defaultPayload();
  const options = leaves(payload).filter((path) => path[0] !== "kind");
  return options.map((path) => [`${kind.key}: ${path.join(".")}`, payload, path] as const);
});

describe("the values of a step", () => {
  it.each(VALUES)("%s changes what the run gets", (_name, payload, path) => {
    expect(payloadToRust(changed(payload, path))).not.toEqual(payloadToRust(payload));
  });
});
