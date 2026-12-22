/** The three numbers of `X.Y.Z`, or null for any other text. */
function parts(version: string): number[] | null {
  return /^\d+\.\d+\.\d+$/.test(version) ? version.split(".").map(Number) : null;
}

/** True when `a` is a newer `X.Y.Z` version than `b`. The numbers are
 * compared, not the text. A version is newer than a text that is none. */
export function isNewerVersion(a: string, b: string): boolean {
  const left = parts(a);
  const right = parts(b);
  if (!left || !right) return left !== null;
  const at = left.findIndex((number, index) => number !== right[index]);
  return at !== -1 && left[at]! > right[at]!;
}
