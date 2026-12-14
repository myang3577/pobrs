// The place of a Power Report tooltip: at the pointer, as upstream
// `ComparePowerReportListControl:AddValueTooltip`, and inside the window.

import type { CSSProperties } from "react";

/** Gap between the pointer or the focused name and the tooltip. */
const GAP_PX = 12;
/** Matches the `max-width` of `.compare-power-tooltip` (26rem). */
const TOOLTIP_MAX_WIDTH_PX = 416;
const HALF = 2;

/**
 * The fixed position of a tooltip for the point `(x, y)` of the window. In the lower half of the
 * window the tooltip opens upward, so that it stays in view.
 */
function powerTooltipPosition(x: number, y: number): CSSProperties {
  const rightMost = Math.max(GAP_PX, window.innerWidth - TOOLTIP_MAX_WIDTH_PX - GAP_PX);
  const left = Math.min(x + GAP_PX, rightMost);
  if (y < window.innerHeight / HALF) {
    return { left, top: y + GAP_PX };
  }
  return { bottom: window.innerHeight - y + GAP_PX, left };
}

export { powerTooltipPosition };
