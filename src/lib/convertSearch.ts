export type ConvertDirection = "export" | "import";

export interface ConvertSearch {
  direction: ConvertDirection;
  /** The file that the page starts with, as "Convert" of an open document. */
  file?: string;
}

/** The search of `/tools/convert`. Anything unknown means "PDF to another format". */
export function convertSearch(search: Record<string, unknown>): ConvertSearch {
  const direction = search.direction === "import" ? "import" : "export";
  return typeof search.file === "string" ? { direction, file: search.file } : { direction };
}
