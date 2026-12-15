// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ViewportPosition, ViewportRect, ViewportSize } from "./viewport-place";
import { placeBelow, placeBeside } from "./viewport-place";
import { useLayoutEffect, useState } from "react";
import type { RefObject } from "react";

type AnchorPlacement = "below" | "beside";

/** Options for viewport-clamped tooltip positioning. */
interface ViewportTooltipOptions {
  readonly placement: AnchorPlacement;
  readonly matchAnchorWidth?: boolean | undefined;
}

/** Position and optional anchor-matched width for a viewport-clamped layer. */
interface PlacedLayer {
  readonly left: number;
  readonly top: number;
  readonly width?: number | undefined;
}

const NO_EXTENT = 0;
const UNPLACED: PlacedLayer = { left: NO_EXTENT, top: NO_EXTENT };

function samePlaced(left: PlacedLayer, right: PlacedLayer): boolean {
  return left.left === right.left && left.top === right.top && left.width === right.width;
}

function viewportSize(): ViewportSize {
  return { height: globalThis.innerHeight, width: globalThis.innerWidth };
}

function layerWidth(
  anchor: ViewportRect,
  layer: HTMLElement | null,
  matchAnchorWidth: boolean | undefined,
): number {
  if (matchAnchorWidth === true) {
    return anchor.width;
  }
  return layer?.offsetWidth ?? NO_EXTENT;
}

function computePosition(
  anchor: ViewportRect,
  layer: HTMLElement | null,
  options: ViewportTooltipOptions,
): ViewportPosition {
  const size: ViewportSize = {
    height: layer?.offsetHeight ?? NO_EXTENT,
    width: layerWidth(anchor, layer, options.matchAnchorWidth),
  };
  if (options.placement === "beside") {
    return placeBeside(anchor, size, viewportSize());
  }
  return placeBelow(anchor, size, viewportSize());
}

function placedOf(
  rect: ViewportRect,
  layer: HTMLElement | null,
  options: ViewportTooltipOptions,
): PlacedLayer {
  const pos = computePosition(rect, layer, options);
  if (options.matchAnchorWidth === true) {
    return { ...pos, width: rect.width };
  }
  return pos;
}

function observeResize(
  layer: HTMLElement | null,
  onResize: () => void,
): ResizeObserver | undefined {
  if (layer === null || typeof ResizeObserver === "undefined") {
    return undefined;
  }
  const observer = new ResizeObserver(onResize);
  observer.observe(layer);
  return observer;
}

/**
 * Tracks `anchorRef` and clamps `layerRef` inside the window on layout, resize, scroll, and
 * content size changes (for example when async gem or item stat-diff lines load).
 */
function useViewportTooltip(
  anchorRef: RefObject<HTMLElement | null>,
  layerRef: RefObject<HTMLElement | null>,
  options: ViewportTooltipOptions,
): PlacedLayer {
  const { placement, matchAnchorWidth = false } = options;
  const [placed, setPlaced] = useState<PlacedLayer>(UNPLACED);
  useLayoutEffect(() => {
    function update(): void {
      const anchor = anchorRef.current;
      if (anchor === null) {
        return;
      }
      const next = placedOf(anchor.getBoundingClientRect(), layerRef.current, {
        matchAnchorWidth,
        placement,
      });
      setPlaced((prev) => {
        if (samePlaced(prev, next)) {
          return prev;
        }
        return next;
      });
    }
    update();
    globalThis.addEventListener("scroll", update, true);
    globalThis.addEventListener("resize", update);
    const observer = observeResize(layerRef.current, update);
    return (): void => {
      globalThis.removeEventListener("scroll", update, true);
      globalThis.removeEventListener("resize", update);
      observer?.disconnect();
    };
  }, [anchorRef, layerRef, matchAnchorWidth, placement]);
  return placed;
}

export { useViewportTooltip };
export type { AnchorPlacement };
