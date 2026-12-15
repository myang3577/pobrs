/** Axis-aligned rectangle in viewport coordinates. */
interface ViewportRect {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
  readonly width: number;
  readonly height: number;
}

/** Width and height in viewport pixels. */
interface ViewportSize {
  readonly width: number;
  readonly height: number;
}

/** Top-left coordinates in viewport pixels. */
interface ViewportPosition {
  readonly left: number;
  readonly top: number;
}

/** Horizontal gap between an anchor and a tooltip beside it (upstream `Tooltip:Draw` uses 5 px). */
const BESIDE_GAP_PX = 5;
/** Margin kept between a clamped layer and the edges of the window. */
const VIEWPORT_MARGIN_PX = 4;

function clamp(value: number, low: number, high: number): number {
  return Math.max(low, Math.min(value, high));
}

function clampAxis(desired: number, extent: number, limit: number): number {
  const maxStart = Math.max(VIEWPORT_MARGIN_PX, limit - extent - VIEWPORT_MARGIN_PX);
  return clamp(desired, VIEWPORT_MARGIN_PX, maxStart);
}

/**
 * Places a tooltip beside `anchor`, as upstream `Tooltip:Draw(x, y, w, h, viewPort)`: to the right
 * when it fits, else to the left (dropping below `anchor` when left still overlaps it), and
 * shifted vertically so it stays inside the window.
 */
function placeBeside(
  anchor: ViewportRect,
  size: ViewportSize,
  viewport: ViewportSize,
): ViewportPosition {
  let desiredLeft = anchor.right + BESIDE_GAP_PX;
  let desiredTop = anchor.top;
  const overflowsRight = desiredLeft + size.width > viewport.width - VIEWPORT_MARGIN_PX;
  if (overflowsRight) {
    desiredLeft = anchor.left - BESIDE_GAP_PX - size.width;
  }
  const left = clampAxis(desiredLeft, size.width, viewport.width);
  if (overflowsRight && left + size.width > anchor.left) {
    desiredTop = anchor.bottom;
  }
  return {
    left,
    top: clampAxis(desiredTop, size.height, viewport.height),
  };
}

/**
 * Places a layer below `anchor`, flipping above `anchor` when the bottom edge would clip and space
 * exists above, then clamping both axes inside the window.
 */
function placeBelow(
  anchor: ViewportRect,
  size: ViewportSize,
  viewport: ViewportSize,
): ViewportPosition {
  let desiredTop = anchor.bottom;
  const overflowsBottom = desiredTop + size.height > viewport.height - VIEWPORT_MARGIN_PX;
  if (overflowsBottom && anchor.top - size.height >= VIEWPORT_MARGIN_PX) {
    desiredTop = anchor.top - size.height;
  }
  return {
    left: clampAxis(anchor.left, size.width, viewport.width),
    top: clampAxis(desiredTop, size.height, viewport.height),
  };
}

export { placeBelow, placeBeside };
export type { ViewportPosition, ViewportRect, ViewportSize };
