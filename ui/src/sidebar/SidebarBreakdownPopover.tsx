// The breakdown follows the row, so its position changes on every hover.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import { useLayoutEffect, useState } from "react";
import { CellBreakdownParts } from "../tabs/calcs/sections/breakdown/CellBreakdownParts";
import type { ShownBreakdown } from "./use-sidebar-breakdown";

const NONE = 0;
/** Space between the breakdown and the edge of the window. */
const WINDOW_GAP_PX = 8;

interface SidebarBreakdownPopoverProps {
  readonly shown: ShownBreakdown;
  readonly popoverRef: RefObject<HTMLElement | null>;
}

/** The top of the breakdown: level with the row, and moved up to stay inside the window. */
function useFittedTop(popoverRef: RefObject<HTMLElement | null>, top: number): number {
  const [fitted, setFitted] = useState(top);
  useLayoutEffect(() => {
    const height = popoverRef.current?.getBoundingClientRect().height ?? NONE;
    const lowest = window.innerHeight - height - WINDOW_GAP_PX;
    setFitted(Math.max(WINDOW_GAP_PX, Math.min(top, lowest)));
  }, [popoverRef, top]);
  return fitted;
}

/**
 * The breakdown of a sidebar stat beside the sidebar, as upstream's sidebar breakdown: the whole
 * breakdown of the Calcs cell of the stat. A pinned breakdown takes the pointer, so it scrolls.
 */
function SidebarBreakdownPopover({ shown, popoverRef }: SidebarBreakdownPopoverProps): JSX.Element {
  const { anchor, breakdown, pinned } = shown;
  const top = useFittedTop(popoverRef, anchor.top);
  return (
    <section
      ref={popoverRef}
      className="sidebar-breakdown-popover"
      aria-label={`${breakdown.label} breakdown`}
      data-pinned={pinned}
      style={{ left: anchor.left, top }}
    >
      <h3>{breakdown.label}</h3>
      <CellBreakdownParts breakdown={breakdown} />
    </section>
  );
}

export { SidebarBreakdownPopover };
