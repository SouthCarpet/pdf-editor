import { useEffect, useRef } from "react";

/** The button that started the work turns disabled and drops the focus on the
 * page behind the dialog. This element takes it. */
export function useFocusWhile<T extends HTMLElement>(isWorking: boolean) {
  const target = useRef<T>(null);
  useEffect(() => {
    if (isWorking) target.current?.focus();
  }, [isWorking]);
  return target;
}
