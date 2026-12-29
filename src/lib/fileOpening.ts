export function pathKey(path: string): string {
  return path.replaceAll("\\", "/").toLowerCase();
}

/** True when the path ends with one of the extensions (small letters, no dot). */
export function hasExtension(path: string, extensions: readonly string[]): boolean {
  const [, extension] = /\.([^.\\/]+)$/.exec(path) ?? [];
  return extension !== undefined && extensions.includes(extension.toLowerCase());
}

export function filterPdfPaths(paths: string[]): string[] {
  return paths.filter((path) => hasExtension(path, ["pdf"]));
}

export function moveItem<T>(items: T[], from: number, to: number): T[] {
  if (from === to || from < 0 || to < 0 || from >= items.length || to >= items.length) {
    return items;
  }
  const next = [...items];
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  return next;
}
