// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import "./anchored-layer.css";
import type { JSX, ReactNode, RefObject } from "react";
import { useLayoutEffect, useState } from "react";
import { createPortal } from "react-dom";

/** The place of the layer: the bottom-left corner and the width of the anchor. */
interface LayerPlace {
  readonly left: number;
  readonly top: number;
  readonly width: number;
}

const UNPLACED: LayerPlace = { left: 0, top: 0, width: 0 };

function samePlace(left: LayerPlace, right: LayerPlace): boolean {
  return left.left === right.left && left.top === right.top && left.width === right.width;
}

/** Follows the anchor when a container scrolls or the window changes size. */
function useAnchorPlace(anchorRef: RefObject<HTMLElement | null>): LayerPlace {
  const [place, setPlace] = useState(UNPLACED);
  useLayoutEffect(() => {
    function update(): void {
      const anchor = anchorRef.current;
      if (anchor === null) {
        return;
      }
      const rect = anchor.getBoundingClientRect();
      const next = { left: rect.left, top: rect.bottom, width: rect.width };
      setPlace((prev) => {
        if (samePlace(prev, next)) {
          return prev;
        }
        return next;
      });
    }
    update();
    globalThis.addEventListener("scroll", update, true);
    globalThis.addEventListener("resize", update);
    return (): void => {
      globalThis.removeEventListener("scroll", update, true);
      globalThis.removeEventListener("resize", update);
    };
  }, [anchorRef]);
  return place;
}

interface AnchoredLayerProps {
  /** The control below which the layer shows. */
  readonly anchorRef: RefObject<HTMLElement | null>;
  readonly className: string;
  readonly children: ReactNode;
}

/**
 * A layer below the anchor, as wide as the anchor, over all other content. Upstream draws an open
 * drop-down list and its tooltips over every control, so no scrolling container clips them.
 * React events of the layer still go to the components that contain it.
 */
function AnchoredLayer({ anchorRef, className, children }: AnchoredLayerProps): JSX.Element {
  const place = useAnchorPlace(anchorRef);
  return createPortal(
    <div className={`anchored-layer ${className}`} style={place}>
      {children}
    </div>,
    document.body,
  );
}

export { AnchoredLayer };
