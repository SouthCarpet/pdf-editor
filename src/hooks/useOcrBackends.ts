import { useEffect } from "react";
import { useOcrBackendsStore } from "@/stores/ocrBackendsStore";

export type OcrEngineId = "tesseract" | "rapidocr";

/** The OCR engines, read again each time a screen opens. Empty until Rust
 * answers, so no screen offers a language that is not there. */
export function useOcrBackends(active = true) {
  const backends = useOcrBackendsStore((state) => state.backends);
  const load = useOcrBackendsStore((state) => state.load);

  useEffect(() => {
    if (active) void load();
  }, [active, load]);

  return backends;
}
