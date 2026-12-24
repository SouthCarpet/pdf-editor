// The font of a text: a button with the current family, and a list of the
// families that a PDF can hold. It opens at the top, with the current family
// and the five most used ones in view. Each family is drawn in its own font,
// and only the rows in view are drawn.
import { useId, useMemo, useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown } from "lucide-react";
import { OptionList } from "@/components/ui/option-list";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { previewFontFamily } from "@/components/workspace/standardTextStyle";
import { familiesOf, useFontList, type FontFamily } from "@/lib/fontList";
import { BASIC_FONTS, countFontUse, readFontUses, topFonts, type FontUses } from "@/lib/fontUses";
import { isOption, movedIndex, optionId, type ListRow } from "@/lib/optionList";

interface FontPickerProps {
  family: string;
  onChoose: (family: string) => void;
}

export function FontPicker({ family, onChoose }: FontPickerProps) {
  const { t } = useTranslation("common");
  const [open, setOpen] = useState(false);
  const fonts = useFontList((s) => s.fonts);
  const load = useFontList((s) => s.load);
  const drawsItself = fonts.every((font) => font.family !== family || font.names_itself);

  function onOpenChange(next: boolean) {
    // A font that was installed a minute ago is in the list.
    if (next) void load();
    setOpen(next);
  }

  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger asChild>
        <button
          type="button"
          aria-label={t("font_picker.current", { font: family })}
          title={t("font_picker.choose")}
          className="k-select flex w-full min-w-0 items-center justify-between gap-2 pr-[var(--space-2)] text-left"
        >
          <span className="truncate" style={drawsItself ? { fontFamily: previewFontFamily(family) } : undefined}>
            {family}
          </span>
          <ChevronDown className="h-4 w-4 shrink-0" aria-hidden="true" />
        </button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        collisionPadding={8}
        className="flex w-72 flex-col gap-1 p-1"
        style={{ maxHeight: "var(--radix-popover-content-available-height)" }}
      >
        <FontFamilyList
          current={family}
          onPick={(picked) => {
            countFontUse(picked);
            setOpen(false);
            onChoose(picked);
          }}
        />
      </PopoverContent>
    </Popover>
  );
}

const plain = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

interface FamilyRow extends FontFamily {
  key: string;
}

/** The current family when the top group does not hold it, the top group, and
 * the full list. A search looks in the full list only, so no family is there
 * twice. */
function groupFamilies(families: FontFamily[], current: string, uses: FontUses, query: string, loading: boolean) {
  const wanted = plain(query.trim());
  const rows = (group: string, list: FontFamily[]): FamilyRow[] =>
    list.map((entry) => ({ ...entry, key: `${group}:${entry.family}` }));
  if (wanted !== "") {
    return { now: [], top: [], all: rows("all", families.filter((f) => plain(f.family).includes(wanted))) };
  }
  const known = new Map(families.map((entry) => [entry.family, entry]));
  // Before the list is there, the group shows what it will hold.
  const installed = loading ? [...Object.keys(uses), ...BASIC_FONTS] : [...known.keys()];
  const top = topFonts(installed, uses).map((family) => known.get(family) ?? { family, namesItself: true });
  const apart = top.length > 0 && !top.some((entry) => entry.family === current) ? known.get(current) : undefined;
  return { now: rows("now", apart ? [apart] : []), top: rows("top", top), all: rows("all", families) };
}

function FontFamilyList({ current, onPick }: { current: string; onPick: (family: string) => void }) {
  const { t } = useTranslation("common");
  const listId = useId();
  const { state, fonts } = useFontList();
  const [uses] = useState(readFontUses);
  const [query, setQuery] = useState("");
  const [moved, setMoved] = useState<string | null>(null);
  const loading = state === "loading";

  const { now, top, all } = useMemo(
    () => groupFamilies(familiesOf(fonts), current, uses, query, loading),
    [fonts, current, uses, query, loading],
  );
  const families = [...now, ...top, ...all];
  const start = query === "" ? families.findIndex((row) => row.family === current) : 0;
  const at = families.findIndex((row) => row.key === moved);
  const active = at >= 0 ? at : Math.max(0, start);
  const activeKey = families[active]?.key ?? null;

  const option = ({ key, family, namesItself }: FamilyRow): ListRow => ({
    key,
    label: family,
    selected: family === current,
    style: namesItself ? { fontFamily: previewFontFamily(family) } : undefined,
  });
  const rows: ListRow[] = [
    ...now.map(option),
    ...(top.length > 0 ? [{ key: "top", heading: t("font_picker.top") }, ...top.map(option)] : []),
    ...(top.length > 0 ? [{ key: "all", heading: t("font_picker.all") }] : []),
    ...all.map(option),
  ];

  function pick(key: string | null) {
    const row = families.find((candidate) => candidate.key === key);
    if (row !== undefined) onPick(row.family);
  }

  function onKeyDown(event: KeyboardEvent) {
    const next = movedIndex(event.key, active, families.length);
    if (next === null && event.key !== "Enter") return;
    event.preventDefault();
    event.stopPropagation();
    if (next === null) pick(activeKey);
    else setMoved(families[next]?.key ?? null);
  }

  return (
    <>
      <input
        type="text"
        role="combobox"
        aria-expanded="true"
        aria-controls={listId}
        aria-activedescendant={activeKey === null ? undefined : optionId(listId, activeKey)}
        aria-label={t("font_picker.search")}
        placeholder={t("font_picker.search")}
        autoComplete="off"
        spellCheck={false}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setMoved(null);
        }}
        onKeyDown={onKeyDown}
        className="k-input w-full shrink-0"
      />
      <OptionList
        id={listId}
        aria-label={t("font_picker.all")}
        rows={rows}
        activeKey={activeKey}
        visibleRows={9}
        onPick={pick}
        // The arrow keys of the search field move in the list.
        tabIndex={-1}
      />
      {rows.some(isOption) || (
        <p className="px-[var(--space-3)] py-1 text-sm text-[var(--color-text-muted)]">{t("font_picker.none")}</p>
      )}
      <FontListStatus />
    </>
  );
}

/** One line under the list: what is still loading, failed or left out. */
function FontListStatus() {
  const { t } = useTranslation("common");
  const { state, hiddenFamilies, load } = useFontList();
  if (state === "ready" && hiddenFamilies === 0) return null;
  const text = {
    loading: t("font_picker.loading"),
    failed: t("font_picker.failed"),
    ready: t("font_picker.hidden", { count: hiddenFamilies }),
  }[state];
  return (
    <div
      role="status"
      className="shrink-0 space-y-2 border-t border-[var(--color-border)] px-[var(--space-3)] py-2 text-xs text-[var(--color-text-muted)]"
    >
      <p>{text}</p>
      {state === "failed" && (
        <button type="button" onClick={() => void load()} className="k-btn k-btn-secondary">
          {t("font_picker.try_again")}
        </button>
      )}
    </div>
  );
}
