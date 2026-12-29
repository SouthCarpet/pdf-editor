// How a row or a message names a file (plan 177 A6, calls 12 and 13).
import { pathKey } from "@/lib/fileOpening";

/** The name of the file, with its extension. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** Letters of a long name that stay visible at its end: enough for the
 * extension and a number or a word before it. */
const END_LETTERS = 10;
const SHORT_NAME = 24;

/** The name in two parts. The first one may be cut on the screen, the second
 * one stays. A short name has no second part. */
export function splitName(name: string): [start: string, end: string] {
  // Letters as a reader counts them: an accent stays with its letter.
  const letters = Array.from(new Intl.Segmenter().segment(name), ({ segment }) => segment);
  if (letters.length <= SHORT_NAME) return [name, ""];
  return [letters.slice(0, -END_LETTERS).join(""), letters.slice(-END_LETTERS).join("")];
}

/** The folders of a path, the drive or the share as the first one. */
function foldersOf(path: string): string[] {
  const [share = ""] = /^\\\\[^\\]+\\[^\\]+/.exec(path.replaceAll("/", "\\")) ?? [];
  const rest = path.slice(share.length).split(/[\\/]/).slice(0, -1).filter(Boolean);
  return share ? [share, ...rest] : rest;
}

function lastFolders(folders: readonly string[], count: number): string {
  if (count < folders.length) return `…\\${folders.slice(-count).join("\\")}`;
  return folders.length === 1 && folders[0].endsWith(":") ? `${folders[0]}\\` : folders.join("\\");
}

const FOLDERS_SHOWN = 2;

/** The short folder of each path. Two files of the list with one name show as
 * many folders as they need to be told apart. */
export function shortFolders(paths: readonly string[]): string[] {
  const files = paths.map((path) => ({
    key: pathKey(path),
    name: fileName(path).toLowerCase(),
    folders: foldersOf(path),
  }));
  return files.map((file) => {
    const twins = files.filter((other) => other.name === file.name && other.key !== file.key);
    let count = FOLDERS_SHOWN;
    const isShared = () => {
      const mine = lastFolders(file.folders, count).toLowerCase();
      return twins.some((twin) => lastFolders(twin.folders, count).toLowerCase() === mine);
    };
    while (count < file.folders.length && isShared()) count += 1;
    return lastFolders(file.folders, count);
  });
}
