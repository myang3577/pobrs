// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { RefObject } from "react";
import { useLayoutEffect } from "react";

const LEFT_END = 0;

/** The right end of the scroll with a display item, else the left end. */
function snappedScroll(panel: HTMLElement, hasDisplayItem: boolean): number {
  if (!hasDisplayItem) {
    return LEFT_END;
  }
  return panel.scrollWidth - panel.clientWidth;
}

/**
 * Upstream `snapHScroll` of `ItemsTab`: each time an item opens as the display item, a tab that
 * scrolls horizontally scrolls to its right end, where the display item is; when the display item
 * closes, it scrolls back to the left end. `openCount` counts up on each open.
 */
function useDisplayItemScroll(
  panelRef: RefObject<HTMLElement | null>,
  hasDisplayItem: boolean,
  openCount: number,
): void {
  useLayoutEffect(() => {
    const panel = panelRef.current;
    if (panel === null) {
      return;
    }
    panel.scrollLeft = snappedScroll(panel, hasDisplayItem);
  }, [hasDisplayItem, openCount, panelRef]);
}

export { useDisplayItemScroll };
