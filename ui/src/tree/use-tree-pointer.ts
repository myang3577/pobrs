// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Dispatch, MouseEvent as ReactMouseEvent, RefObject, SetStateAction } from "react";
import type { Point, ViewTransform } from "./tree-geometry";
import type { TreeNodeKind, TreeNodeView } from "../backend/types";
import { findNodeAt, panBy, zoomAt } from "./tree-geometry";
import { useEffect, useRef, useState } from "react";

interface Hover {
  readonly node: TreeNodeView;
  readonly point: Point;
}

type CanvasMouseEvent = ReactMouseEvent<HTMLCanvasElement>;

interface TreePointer {
  readonly hover: Hover | undefined;
  readonly handlers: {
    readonly onContextMenu: (event: CanvasMouseEvent) => void;
    readonly onMouseDown: (event: CanvasMouseEvent) => void;
    readonly onMouseLeave: () => void;
    readonly onMouseMove: (event: CanvasMouseEvent) => void;
    readonly onMouseUp: (event: CanvasMouseEvent) => void;
  };
}

const MAX_WHEEL_DELTA_PX = 240;
const WHEEL_ZOOM_SENSITIVITY = 0.0018;
const LINE_HEIGHT_PX = 24;
const PAGE_HEIGHT_PX = 400;

/** A press that moves farther than this many pixels is a drag, not a click. */
const CLICK_SLOP = 4;

function localPointFrom(element: Element, clientX: number, clientY: number): Point {
  const rect = element.getBoundingClientRect();
  return { x: clientX - rect.left, y: clientY - rect.top };
}

function localPoint(event: CanvasMouseEvent): Point {
  return localPointFrom(event.currentTarget, event.clientX, event.clientY);
}

function normalizeWheelDeltaY(event: WheelEvent): number {
  if (event.deltaMode === 1) {
    return event.deltaY * LINE_HEIGHT_PX;
  }
  if (event.deltaMode === 2) {
    return event.deltaY * PAGE_HEIGHT_PX;
  }
  return event.deltaY;
}

function proportionalZoomFactor(event: WheelEvent): number {
  const clamped = Math.max(
    -MAX_WHEEL_DELTA_PX,
    Math.min(MAX_WHEEL_DELTA_PX, normalizeWheelDeltaY(event)),
  );
  return Math.exp(-clamped * WHEEL_ZOOM_SENSITIVITY);
}

function isClick(from: Point, to: Point): boolean {
  return Math.hypot(to.x - from.x, to.y - from.y) <= CLICK_SLOP;
}

interface TreePointerOptions {
  readonly canvasRef: RefObject<HTMLCanvasElement | null>;
  readonly nodes: readonly TreeNodeView[];
  /** Active node hit radii in tree units (sprite radii when sprites draw, else `NODE_RADIUS`). */
  readonly nodeRadii?: Readonly<Record<TreeNodeKind, number>> | undefined;
  /** Skips hidden `PoE` 2 base class start nodes when sprite mode draws the center wheel. */
  readonly skipHiddenClassStarts?: boolean | undefined;
  readonly fit: ViewTransform;
  readonly view: ViewTransform;
  readonly setView: Dispatch<SetStateAction<ViewTransform | undefined>>;
  /** Called with the id of a node that the user clicks. */
  readonly onNodeClick: (nodeId: number) => void;
  /** Called when the user right-clicks a node. Returning `true` suppresses the browser menu. */
  readonly onNodeContextMenu?: ((node: TreeNodeView, point: Point) => boolean) | undefined;
}

interface WheelZoomOptions {
  readonly canvas: HTMLCanvasElement | null;
  readonly fitRef: RefObject<ViewTransform>;
  readonly setView: Dispatch<SetStateAction<ViewTransform | undefined>>;
  readonly onZoom: () => void;
}

function attachWheelZoom({
  canvas,
  fitRef,
  setView,
  onZoom,
}: WheelZoomOptions): (() => void) | undefined {
  if (canvas === null) {
    return undefined;
  }
  function handleWheel(event: WheelEvent): void {
    event.preventDefault();
    if (event.deltaY === 0 || canvas === null) {
      return;
    }
    const point = localPointFrom(canvas, event.clientX, event.clientY);
    const factor = proportionalZoomFactor(event);
    onZoom();
    setView((prev) => zoomAt(prev ?? fitRef.current, factor, point));
  }
  canvas.addEventListener("wheel", handleWheel, { passive: false });
  return (): void => {
    canvas.removeEventListener("wheel", handleWheel);
  };
}

/**
 * Pan with a drag, zoom smoothly with a non-passive wheel listener, track the node under the
 * pointer, and report a click on a node. A drag does not click.
 */
function useTreePointer({
  canvasRef,
  nodes,
  nodeRadii,
  skipHiddenClassStarts,
  fit,
  view,
  setView,
  onNodeClick,
  onNodeContextMenu,
}: TreePointerOptions): TreePointer {
  const dragFrom = useRef<Point | undefined>(undefined);
  const pressedAt = useRef<Point | undefined>(undefined);
  const fitRef = useRef(fit);
  const [hover, setHover] = useState<Hover>();

  useEffect(() => {
    fitRef.current = fit;
  }, [fit]);

  useEffect(
    () =>
      attachWheelZoom({
        canvas: canvasRef.current,
        fitRef,
        onZoom: () => {
          setHover(undefined);
        },
        setView,
      }),
    [canvasRef, setView],
  );

  function onMouseMove(event: CanvasMouseEvent): void {
    const point = localPoint(event);
    if (dragFrom.current !== undefined) {
      const from = dragFrom.current;
      dragFrom.current = point;
      setView((prev) => panBy(prev ?? fitRef.current, from, point));
      setHover(undefined);
      return;
    }
    const node = findNodeAt(nodes, { nodeRadii, point, skipHiddenClassStarts, view });
    setHover(node && { node, point });
  }

  function onMouseUp(event: CanvasMouseEvent): void {
    dragFrom.current = undefined;
    const from = pressedAt.current;
    pressedAt.current = undefined;
    const point = localPoint(event);
    if (from === undefined || !isClick(from, point)) {
      return;
    }
    const node = findNodeAt(nodes, { nodeRadii, point, skipHiddenClassStarts, view });
    if (node !== undefined) {
      onNodeClick(node.id);
    }
  }

  function onContextMenu(event: CanvasMouseEvent): void {
    if (onNodeContextMenu === undefined) {
      return;
    }
    const point = localPoint(event);
    const node = findNodeAt(nodes, { nodeRadii, point, skipHiddenClassStarts, view });
    if (node !== undefined && onNodeContextMenu(node, point)) {
      event.preventDefault();
    }
  }

  return {
    handlers: {
      onContextMenu,
      onMouseDown: (event) => {
        if (event.button !== 0) {
          return;
        }
        pressedAt.current = localPoint(event);
        dragFrom.current = pressedAt.current;
      },
      onMouseLeave: () => {
        dragFrom.current = undefined;
        pressedAt.current = undefined;
        setHover(undefined);
      },
      onMouseMove,
      onMouseUp,
    },
    hover,
  };
}

export { useTreePointer };
export type { Hover };
