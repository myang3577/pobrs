// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Point, ViewTransform } from "./tree-geometry";
import type { MouseEvent as ReactMouseEvent, WheelEvent as ReactWheelEvent } from "react";
import { findNodeAt, panBy, zoomAt } from "./tree-geometry";
import { useRef, useState } from "react";
import type { TreeNodeView } from "../backend/types";

interface Hover {
  readonly node: TreeNodeView;
  readonly point: Point;
}

type CanvasMouseEvent = ReactMouseEvent<HTMLCanvasElement>;

interface TreePointer {
  readonly hover: Hover | undefined;
  readonly handlers: {
    readonly onMouseDown: (event: CanvasMouseEvent) => void;
    readonly onMouseLeave: () => void;
    readonly onMouseMove: (event: CanvasMouseEvent) => void;
    readonly onMouseUp: () => void;
    readonly onWheel: (event: ReactWheelEvent<HTMLCanvasElement>) => void;
  };
}

const ZOOM_STEP = 1.15;

function localPoint(event: CanvasMouseEvent): Point {
  const rect = event.currentTarget.getBoundingClientRect();
  return { x: event.clientX - rect.left, y: event.clientY - rect.top };
}

function zoomFactor(deltaY: number): number {
  if (deltaY < 0) {
    return ZOOM_STEP;
  }
  return 1 / ZOOM_STEP;
}

/** Pan with a drag, zoom with the wheel, and track the node under the pointer. */
function useTreePointer(
  nodes: readonly TreeNodeView[],
  view: ViewTransform,
  setView: (view: ViewTransform) => void,
): TreePointer {
  const dragFrom = useRef<Point | undefined>(undefined);
  const [hover, setHover] = useState<Hover>();

  function onMouseMove(event: CanvasMouseEvent): void {
    const point = localPoint(event);
    if (dragFrom.current !== undefined) {
      setView(panBy(view, dragFrom.current, point));
      dragFrom.current = point;
      setHover(undefined);
      return;
    }
    const node = findNodeAt(nodes, view, point);
    setHover(node && { node, point });
  }

  function endDrag(): void {
    dragFrom.current = undefined;
  }

  return {
    handlers: {
      onMouseDown: (event) => {
        dragFrom.current = localPoint(event);
      },
      onMouseLeave: () => {
        endDrag();
        setHover(undefined);
      },
      onMouseMove,
      onMouseUp: endDrag,
      onWheel: (event) => {
        setView(zoomAt(view, zoomFactor(event.deltaY), localPoint(event)));
      },
    },
    hover,
  };
}

export { useTreePointer };
export type { Hover };
