// One press of the pointer on a wheel or a slider. All changes of one item in
// one press are one step of Undo, for as long as the press takes
// (`annotationHistory.ts`).

let current: symbol | null = null;

function endGesture(): void {
  current = null;
  window.removeEventListener("pointerup", endGesture, true);
  window.removeEventListener("pointercancel", endGesture, true);
}

/** Call at pointerdown. The gesture ends when the pointer goes up anywhere. */
export function beginGesture(): void {
  current = Symbol("gesture");
  window.addEventListener("pointerup", endGesture, true);
  window.addEventListener("pointercancel", endGesture, true);
}

export function currentGesture(): symbol | null {
  return current;
}
