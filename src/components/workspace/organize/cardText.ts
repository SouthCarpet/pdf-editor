// The words of one card: the place of the page in the new file, its old place
// when that differs, and what is changed on it.
import type { TFunction } from "i18next";
import type { PageEntry, Rotation } from "../tools/organizeModel";

type T = TFunction<"tools">;

const TURNS: Record<Rotation, (t: T) => string | null> = {
  0: () => null,
  90: (t) => t("tools:organize.turned_right"),
  180: (t) => t("tools:organize.turned_180"),
  270: (t) => t("tools:organize.turned_left"),
};

/** Where a page that the file does not have at this place comes from. */
function originText(t: T, page: PageEntry): string | null {
  if (page.blank) return t("tools:organize.blank_page");
  if (page.imported) {
    const name = page.imported.path.split(/[\\/]/).pop() ?? "";
    return t("tools:organize.page_of_file", { page: page.imported.page + 1, name });
  }
  if (page.duplicate) return t("tools:organize.copy_of", { page: (page.originalIndex ?? 0) + 1 });
  return null;
}

export interface CardText {
  /** The place in the new file; none for a deleted page. */
  place: number | null;
  /** "was 7", only when the place is not the old one. */
  was: string | null;
  /** What is changed on the page, the most important first. */
  states: string[];
  /** All of it for a screen reader. */
  label: string;
}

export function cardText(t: T, page: PageEntry, place: number | undefined): CardText {
  const origin = originText(t, page);
  const old = origin === null && page.originalIndex !== null ? page.originalIndex + 1 : null;
  const was =
    old !== null && (page.deleted || old !== place) ? t("tools:organize.was", { page: old }) : null;
  const deleted = page.deleted ? t("tools:organize.deleted") : null;
  const states = [deleted, origin, TURNS[page.rotation](t)].filter((text) => text !== null);
  const number = place === undefined ? null : t("tools:organize.page_number", { page: place });
  const label = [number, was, ...states].filter((text) => text !== null).join(", ");
  return { place: place ?? null, was, states, label };
}
