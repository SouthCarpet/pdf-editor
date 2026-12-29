import {
  useEffect,
  useId,
  useLayoutEffect,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type RefObject,
} from "react";
import type * as pdfjs from "pdfjs-dist";
import { useTranslation } from "react-i18next";
import { commandForEvent } from "@/lib/shortcutRegistry";
import { shortcutFocus, type GridDirection, type ShortcutAction } from "../shortcuts";
import { newPlaces, type OrganizeState } from "../tools/organizeModel";
import {
  columnsFor,
  offsetToShow,
  ROW_HEIGHT,
  rowsFor,
  shownCards,
  type GridSize,
} from "./gridLayout";
import { OrganizeCard } from "./OrganizeCard";
import { useGridDrag, type GridDrag } from "./useGridDrag";

export interface GridActions {
  /** Moves the focus to a card. `extend` selects all cards up to it. */
  focusAt: (index: number, extend: boolean) => void;
  pick: (id: string, keys: { shift: boolean; ctrl: boolean }) => void;
  toggleFocused: () => void;
  selectAll: () => void;
  deleteOrPutBack: () => void;
  moveBy: (step: number) => void;
  drop: (id: string, slot: number) => void;
}

interface Props {
  gridRef: RefObject<HTMLDivElement | null>;
  pdf: pdfjs.PDFDocumentProxy;
  org: OrganizeState;
  focusId: string | null;
  actions: GridActions;
}

/** The size and the scroll offset of the grid. */
function useViewport(grid: RefObject<HTMLDivElement | null>) {
  const [size, setSize] = useState<GridSize>({ width: 0, height: 0 });
  const [scrollTop, setScrollTop] = useState(0);
  useLayoutEffect(() => {
    const element = grid.current;
    if (!element) return;
    const measure = () => setSize({ width: element.clientWidth, height: element.clientHeight });
    measure();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    observer?.observe(element);
    return () => observer?.disconnect();
  }, [grid]);
  return { size, scrollTop, setScrollTop };
}

function stepOf(direction: GridDirection, columns: number): number {
  const steps = { left: -1, right: 1, up: -columns, down: columns };
  return steps[direction];
}

interface KeyContext {
  index: number;
  count: number;
  columns: number;
  page: number;
  extend: boolean;
}

/** Runs the command of a key. False when the grid has no use for it. */
function runGridKey(action: ShortcutAction, actions: GridActions, context: KeyContext): boolean {
  const { index, count, columns, page, extend } = context;
  const go = (to: number, isRange = extend) =>
    actions.focusAt(Math.min(count - 1, Math.max(0, to)), isRange);
  switch (action.type) {
    case "grid-focus":
    case "grid-extend":
      go(index + stepOf(action.direction, columns), action.type === "grid-extend");
      return true;
    case "grid-move":
      actions.moveBy(stepOf(action.direction, columns));
      return true;
    case "grid-select":
      actions.toggleFocused();
      return true;
    case "grid-select-all":
      actions.selectAll();
      return true;
    case "grid-delete":
      actions.deleteOrPutBack();
      return true;
    case "first-page":
      go(0);
      return true;
    case "last-page":
      go(count - 1);
      return true;
    case "previous-page":
      go(index - page);
      return true;
    case "next-page":
      go(index + page);
      return true;
    default:
      return false;
  }
}

/** The line where the pages land, and how many are held. */
function DropMarker({ drag, columns, count }: { drag: GridDrag; columns: number; count: number }) {
  const { t } = useTranslation("tools");
  return (
    <>
      <div
        aria-hidden="true"
        data-drop-marker={drag.slot}
        className="pointer-events-none absolute w-0.5 bg-[var(--color-accent)]"
        style={{
          left: `${(drag.column * 100) / columns}%`,
          top: drag.row * ROW_HEIGHT + 8,
          height: ROW_HEIGHT - 16,
        }}
      />
      <div
        aria-hidden="true"
        className="pointer-events-none fixed z-10 border border-[var(--color-border-strong)] bg-[var(--color-surface-raised)] px-2 py-1 text-[length:var(--text-sm)]"
        style={{ left: drag.at.x + 14, top: drag.at.y + 14 }}
      >
        {t("organize.drag_count", { count })}
      </div>
    </>
  );
}

/** Every page once, in the order of the new file. Only the cards in view and a
 * few rows around them are in the document. The grid itself holds the focus,
 * so the focus stays when its card scrolls away. */
export function OrganizeGrid({ gridRef, pdf, org, focusId, actions }: Props) {
  const { t } = useTranslation("tools");
  const cardId = useId();
  const { size, scrollTop, setScrollTop } = useViewport(gridRef);
  const count = org.pages.length;
  const columns = columnsFor(size.width);
  const { first, end } = shownCards(scrollTop, size.height, columns, count);
  const places = newPlaces(org);
  const selected = new Set(org.selectedIds);
  const focusIndex = org.pages.findIndex((page) => page.id === focusId);
  const { drag, onPressCard, gridProps } = useGridDrag({
    grid: gridRef,
    columns,
    count,
    onDrop: actions.drop,
  });
  const heldCount = drag === null ? 0 : selected.has(drag.id) ? selected.size : 1;
  const isHeld = (id: string) =>
    drag !== null && (id === drag.id || (selected.has(drag.id) && selected.has(id)));

  useEffect(() => {
    const element = gridRef.current;
    if (!element || focusIndex < 0 || size.height === 0) return;
    const offset = offsetToShow(focusIndex, columns, element.scrollTop, size.height);
    if (offset !== null) element.scrollTop = offset;
  }, [columns, focusIndex, gridRef, size.height]);

  function onKeyDown(event: KeyboardEvent) {
    const action = commandForEvent(event.nativeEvent, shortcutFocus(event.target));
    if (action === null) return;
    const handled = runGridKey(action, actions, {
      index: Math.max(0, focusIndex),
      count,
      columns,
      page: columns * Math.max(1, Math.floor(size.height / ROW_HEIGHT)),
      extend: event.shiftKey,
    });
    if (!handled) return;
    event.preventDefault();
    event.stopPropagation();
  }

  const domId = (id: string) => `${cardId}-${id}`;
  const isFocusShown = focusIndex >= first && focusIndex < end;

  return (
    <div
      ref={gridRef}
      role="listbox"
      tabIndex={0}
      data-page-grid
      aria-multiselectable="true"
      aria-label={t("organize.grid_label")}
      aria-activedescendant={isFocusShown && focusId !== null ? domId(focusId) : undefined}
      onKeyDown={onKeyDown}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
      className="group/grid relative min-h-0 flex-1 overflow-y-auto overflow-x-hidden bg-[var(--color-well)] focus-visible:outline-none"
      {...gridProps}
    >
      <div
        role="presentation"
        className="relative"
        style={{ height: rowsFor(count, columns) * ROW_HEIGHT }}
      >
        {org.pages.slice(first, end).map((page, at) => {
          const index = first + at;
          return (
            <OrganizeCard
              key={page.id}
              pdf={pdf}
              page={page}
              place={places.get(page.id)}
              domId={domId(page.id)}
              style={{
                left: `${((index % columns) * 100) / columns}%`,
                top: Math.floor(index / columns) * ROW_HEIGHT,
                width: `${100 / columns}%`,
                height: ROW_HEIGHT,
              }}
              selected={selected.has(page.id)}
              focused={page.id === focusId}
              held={isHeld(page.id)}
              position={index + 1}
              total={count}
              onPress={onPressCard}
              onPick={(event: MouseEvent, id: string) =>
                actions.pick(id, { shift: event.shiftKey, ctrl: event.ctrlKey || event.metaKey })
              }
            />
          );
        })}
        {drag && <DropMarker drag={drag} columns={columns} count={heldCount} />}
      </div>
    </div>
  );
}
