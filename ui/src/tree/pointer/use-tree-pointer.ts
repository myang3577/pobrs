// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Dispatch, MouseEvent as ReactMouseEvent, RefObject, SetStateAction } from "react";
import type { Point, ViewTransform } from "../tree-geometry";
import type { TreeNodeKind, TreeNodeView } from "../../backend/types";
import { clearPress, isModifiedClick, pressOf, runModifiedClick } from "./press";
import { useEffect, useRef, useState } from "react";
import type { FrameCoalescer } from "./frame-coalescer";
import type { PressState } from "./press";
import type { WheelStep } from "./alloc-mode-wheel";
import type { ZoomStep } from "./use-view-steps";
import { findNodeAt } from "../tree-geometry";
import { useViewSteps } from "./use-view-steps";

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
  /**
   * Called when the user right-clicks a node, with whether Shift is down. Returning `true`
   * suppresses the browser menu.
   */
  readonly onNodeContextMenu?:
    | ((node: TreeNodeView, point: Point, shift: boolean) => boolean)
    | undefined;
  /** Called when wheel zoom or drag pan moves the canvas viewport. */
  readonly onViewportChange?: (() => void) | undefined;
  /**
   * Called on a Ctrl+Shift-click of a node: a left click allocates it in weapon set 1, a right
   * click in weapon set 2, a middle click in weapon set 3. Absent when the game has no weapon sets.
   */
  readonly onNodeWeaponSetClick?: ((nodeId: number, weaponSet: 1 | 2 | 3) => void) | undefined;
  /** Called on an Alt+wheel step instead of a zoom. Absent when Alt+wheel zooms. */
  readonly onAltWheel?: ((step: WheelStep) => void) | undefined;
}

/** A wheel turn up (away from the user) is a step up. */
function wheelStepOf(event: WheelEvent): WheelStep {
  if (event.deltaY < 0) {
    return 1;
  }
  return -1;
}

/** The latest callbacks of the options, for the listeners that attach once. */
type PointerCallbacks = Pick<TreePointerOptions, "onAltWheel" | "onViewportChange">;

interface WheelZoomOptions {
  readonly canvas: HTMLCanvasElement | null;
  readonly fitRef: RefObject<ViewTransform>;
  readonly zoom: FrameCoalescer<ZoomStep>;
  readonly onZoom: () => void;
  readonly callbacksRef: RefObject<PointerCallbacks>;
}

function attachWheelZoom({
  canvas,
  fitRef,
  zoom,
  onZoom,
  callbacksRef,
}: WheelZoomOptions): (() => void) | undefined {
  if (canvas === null) {
    return undefined;
  }
  function handleWheel(event: WheelEvent): void {
    event.preventDefault();
    if (event.deltaY === 0 || canvas === null) {
      return;
    }
    const { onAltWheel } = callbacksRef.current;
    if (event.altKey && onAltWheel !== undefined) {
      onAltWheel(wheelStepOf(event));
      return;
    }
    const point = localPointFrom(canvas, event.clientX, event.clientY);
    onZoom();
    zoom.queue({ factor: proportionalZoomFactor(event), fit: fitRef.current, point });
  }
  canvas.addEventListener("wheel", handleWheel, { passive: false });
  return (): void => {
    canvas.removeEventListener("wheel", handleWheel);
  };
}

function nodeAtPoint(options: TreePointerOptions, point: Point): TreeNodeView | undefined {
  return findNodeAt(options.nodes, {
    nodeRadii: options.nodeRadii,
    point,
    skipHiddenClassStarts: options.skipHiddenClassStarts,
    view: options.view,
  });
}

function clickNodeAt(options: TreePointerOptions, point: Point): void {
  const node = nodeAtPoint(options, point);
  if (node !== undefined) {
    options.onNodeClick(node.id);
  }
}

function handlePointerUp(
  event: CanvasMouseEvent,
  press: PressState,
  options: TreePointerOptions & { readonly zoom: (factor: number, point: Point) => void },
): void {
  const { contextMenu, modified, pressedAt } = press;
  clearPress(press);
  const point = localPoint(event);
  if (pressedAt === undefined || !isClick(pressedAt, point)) {
    return;
  }
  if (modified) {
    runModifiedClick(event, point, { ...options, nodeAt: (at) => nodeAtPoint(options, at) });
  } else if (!contextMenu) {
    clickNodeAt(options, point);
  }
}

function handlePointerContextMenu(
  event: CanvasMouseEvent,
  press: PressState,
  options: TreePointerOptions,
): void {
  clearPress(press);
  press.contextMenu = true;
  if (options.onNodeContextMenu === undefined) {
    return;
  }
  const point = localPoint(event);
  const node = nodeAtPoint(options, point);
  if (node !== undefined && options.onNodeContextMenu(node, point, event.shiftKey)) {
    event.preventDefault();
  }
}

/**
 * Pan with a drag, zoom smoothly with a non-passive wheel listener, track the node under the
 * pointer, and report a click on a node. A drag does not click.
 */
function useTreePointer(options: TreePointerOptions): TreePointer {
  const { canvasRef, fit, setView, onViewportChange } = options;
  const pressRef = useRef<PressState>({
    contextMenu: false,
    dragFrom: undefined,
    modified: false,
    pressedAt: undefined,
  });
  const fitRef = useRef(fit);
  const callbacksRef = useRef<PointerCallbacks>({
    onAltWheel: options.onAltWheel,
    onViewportChange,
  });
  const [hover, setHover] = useState<Hover>();
  const steps = useViewSteps(setView);

  useEffect(() => {
    fitRef.current = fit;
    callbacksRef.current = { onAltWheel: options.onAltWheel, onViewportChange };
  }, [fit, onViewportChange, options.onAltWheel]);

  useEffect(
    () =>
      attachWheelZoom({
        callbacksRef,
        canvas: canvasRef.current,
        fitRef,
        onZoom: () => {
          setHover(undefined);
          callbacksRef.current.onViewportChange?.();
        },
        zoom: steps.zoom,
      }),
    [canvasRef, steps],
  );

  function onMouseMove(event: CanvasMouseEvent): void {
    const point = localPoint(event);
    const { dragFrom } = pressRef.current;
    if (dragFrom !== undefined) {
      pressRef.current.dragFrom = point;
      callbacksRef.current.onViewportChange?.();
      steps.pan.queue({ fit: fitRef.current, from: dragFrom, to: point });
      setHover(undefined);
      return;
    }
    const node = nodeAtPoint(options, point);
    // Without a node the state stays `undefined`, and React skips the render of an equal state.
    setHover(node && { node, point });
  }

  return {
    handlers: {
      onContextMenu: (event) => {
        if (pressRef.current.modified || isModifiedClick(event)) {
          // A Ctrl-click zooms on release, so the browser menu stays closed.
          event.preventDefault();
          return;
        }
        handlePointerContextMenu(event, pressRef.current, options);
      },
      onMouseDown: (event) => {
        const press = pressOf(event, localPoint(event));
        if (press !== undefined) {
          pressRef.current = press;
        }
      },
      onMouseLeave: () => {
        // A drag that ends applies its last pan now, not on the next frame.
        steps.pan.flush();
        clearPress(pressRef.current);
        setHover(undefined);
      },
      onMouseMove,
      onMouseUp: (event) => {
        steps.pan.flush();
        handlePointerUp(event, pressRef.current, {
          ...options,
          zoom: (factor, point) => {
            callbacksRef.current.onViewportChange?.();
            steps.zoom.queue({ factor, fit: fitRef.current, point });
          },
        });
      },
    },
    hover,
  };
}

export { useTreePointer };
export type { Hover, TreePointerOptions };
