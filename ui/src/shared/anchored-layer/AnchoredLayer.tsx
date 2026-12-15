// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import "./anchored-layer.css";
import type { JSX, ReactNode, RefObject } from "react";
import type { AnchorPlacement } from "./use-viewport-tooltip";
import { createPortal } from "react-dom";
import { useRef } from "react";
import { useViewportTooltip } from "./use-viewport-tooltip";

interface AnchoredLayerProps {
  /** The control to which the layer is anchored. */
  readonly anchorRef: RefObject<HTMLElement | null>;
  /** Where the layer sits relative to the anchor (`below` matches its width; `beside` floats). */
  readonly placement?: AnchorPlacement | undefined;
  readonly className: string;
  readonly children: ReactNode;
}

/**
 * A viewport-clamped layer anchored to a control, rendered over all other content. Upstream draws
 * open drop-down lists and tooltips over every control and keeps them inside the window. React
 * events of the layer still go to the components that contain it.
 */
function AnchoredLayer({
  anchorRef,
  placement = "below",
  className,
  children,
}: AnchoredLayerProps): JSX.Element {
  const layerRef = useRef<HTMLDivElement>(null);
  const place = useViewportTooltip(anchorRef, layerRef, {
    matchAnchorWidth: placement === "below",
    placement,
  });
  return createPortal(
    <div ref={layerRef} className={`anchored-layer ${className}`} style={place}>
      {children}
    </div>,
    document.body,
  );
}

export { AnchoredLayer };
