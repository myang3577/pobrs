// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, ReactNode, RefObject } from "react";
import type { AnchorPlacement } from "./use-viewport-tooltip";
import { useRef } from "react";
import { useViewportTooltip } from "./use-viewport-tooltip";

interface ViewportTooltipProps {
  /** Element beside or below which the floating tooltip sits. */
  readonly anchorRef: RefObject<HTMLElement | null>;
  readonly placement?: AnchorPlacement | undefined;
  readonly className: string;
  readonly role?: "tooltip" | undefined;
  readonly children: ReactNode;
}

/**
 * A fixed-position tooltip kept inside the window relative to `anchorRef`. Stays in its parent
 * DOM tree (unlike `AnchoredLayer`) while still escaping scroll clipping and clamping to the
 * viewport.
 */
function ViewportTooltip({
  anchorRef,
  placement = "beside",
  className,
  role,
  children,
}: ViewportTooltipProps): JSX.Element {
  const layerRef = useRef<HTMLDivElement>(null);
  const place = useViewportTooltip(anchorRef, layerRef, { placement });
  return (
    <div ref={layerRef} className={className} role={role} style={place}>
      {children}
    </div>
  );
}

export { ViewportTooltip };
