// The place of the bar of a selected text item. All values are pixels from
// the top left corner of the page.
import type { ScreenRect } from "./detectedFieldGeometry";

export interface VisibleArea {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

interface Size {
  width: number;
  height: number;
}

/** The space between the item and the bar. */
const ITEM_GAP = 6;
/** The space between the bar and the edge of the viewer. */
export const EDGE_GAP = 8;

/** Under the item, or over it when there is no room below. With no room on
 * both sides the bar goes to the edge that is farther from the item. The
 * result is inside `visible` when the bar fits there. */
export function placeStrip(item: ScreenRect, strip: Size, visible: VisibleArea): { left: number; top: number } {
  const highest = visible.top + EDGE_GAP;
  const lowest = visible.bottom - EDGE_GAP - strip.height;
  const rightmost = visible.right - EDGE_GAP - strip.width;
  const below = item.y + item.height + ITEM_GAP;
  const above = item.y - ITEM_GAP - strip.height;
  const moreRoomAbove = item.y - visible.top > visible.bottom - (item.y + item.height);
  const top = below > lowest && (above >= highest || moreRoomAbove) ? above : below;
  return {
    left: Math.max(visible.left + EDGE_GAP, Math.min(item.x, rightmost)),
    top: Math.max(highest, Math.min(top, lowest)),
  };
}
