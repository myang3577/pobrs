// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, ReactNode } from "react";
import { useLayoutEffect, useRef } from "react";

/**
 * Where a popover goes relative to its anchor: `beside` to the right, or to the left when the
 * right has no room, as upstream tooltips; `left` always to the left; `above` over the anchor.
 */
type Placement = "above" | "beside" | "left";

interface AnchoredPopoverProps {
  /** The bounds of the hovered element, in viewport coordinates. */
  readonly anchor: DOMRect;
  readonly placement: Placement;
  readonly label: string;
  readonly className?: string | undefined;
  readonly children: ReactNode;
}

interface Size {
  readonly width: number;
  readonly height: number;
}

const GAP_PX = 4;
const ORIGIN = 0;

function clamp(value: number, highest: number): number {
  return Math.max(ORIGIN, Math.min(value, highest));
}

/** The top left corner of a popover of `size` at `anchor`, inside the viewport. */
function popoverPosition(
  anchor: DOMRect,
  size: Size,
  placement: Placement,
): { readonly left: number; readonly top: number } {
  const width = globalThis.innerWidth;
  const height = globalThis.innerHeight;
  const leftOfAnchor = anchor.left - GAP_PX - size.width;
  if (placement === "above") {
    return {
      left: clamp(anchor.left, width - size.width),
      top: clamp(anchor.top - size.height, height - size.height),
    };
  }
  let left = anchor.right + GAP_PX;
  if (placement === "left" || left + size.width > width) {
    left = leftOfAnchor;
  }
  return {
    left: clamp(left, width - size.width),
    top: clamp(anchor.top, height - size.height),
  };
}

/** A hover preview that floats next to the element that the user hovers. */
function AnchoredPopover({
  anchor,
  placement,
  label,
  className,
  children,
}: AnchoredPopoverProps): JSX.Element {
  const ref = useRef<HTMLElement>(null);
  // The position needs the size of the popover, so it is set after the popover renders.
  useLayoutEffect(() => {
    const element = ref.current;
    if (element !== null) {
      const size = { height: element.offsetHeight, width: element.offsetWidth };
      const { left, top } = popoverPosition(anchor, size, placement);
      element.style.left = `${left}px`;
      element.style.top = `${top}px`;
    }
  });
  let classes = "compare-item-preview";
  if (className !== undefined) {
    classes = `${classes} ${className}`;
  }
  return (
    <aside ref={ref} aria-label={label} className={classes}>
      {children}
    </aside>
  );
}

export { AnchoredPopover };
