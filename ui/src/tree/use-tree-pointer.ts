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
    readonly onMouseUp: (event: CanvasMouseEvent) => void;
    readonly onWheel: (event: ReactWheelEvent<HTMLCanvasElement>) => void;
  };
}

const ZOOM_STEP = 1.15;

/** A press that moves farther than this many pixels is a drag, not a click. */
const CLICK_SLOP = 4;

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

function isClick(from: Point, to: Point): boolean {
  return Math.hypot(to.x - from.x, to.y - from.y) <= CLICK_SLOP;
}

interface TreePointerOptions {
  readonly nodes: readonly TreeNodeView[];
  readonly view: ViewTransform;
  readonly setView: (view: ViewTransform) => void;
  /** Called with the id of a node that the user clicks. */
  readonly onNodeClick: (nodeId: number) => void;
}

/**
 * Pan with a drag, zoom with the wheel, track the node under the pointer, and report a click on
 * a node. A drag does not click.
 */
function useTreePointer({ nodes, view, setView, onNodeClick }: TreePointerOptions): TreePointer {
  const dragFrom = useRef<Point | undefined>(undefined);
  const pressedAt = useRef<Point | undefined>(undefined);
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

  function onMouseUp(event: CanvasMouseEvent): void {
    endDrag();
    const from = pressedAt.current;
    pressedAt.current = undefined;
    const point = localPoint(event);
    if (from === undefined || !isClick(from, point)) {
      return;
    }
    const node = findNodeAt(nodes, view, point);
    if (node !== undefined) {
      onNodeClick(node.id);
    }
  }

  return {
    handlers: {
      onMouseDown: (event) => {
        pressedAt.current = localPoint(event);
        dragFrom.current = pressedAt.current;
      },
      onMouseLeave: () => {
        endDrag();
        pressedAt.current = undefined;
        setHover(undefined);
      },
      onMouseMove,
      onMouseUp,
      onWheel: (event) => {
        setView(zoomAt(view, zoomFactor(event.deltaY), localPoint(event)));
      },
    },
    hover,
  };
}

export { useTreePointer };
export type { Hover };
