// Zero, one, and matrix entries read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// DOM nodes and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { drawTreeBase, drawTreeOverlay } from "./tree-layers";
import { useCallback, useEffect, useRef } from "react";
import type { DrawState } from "./tree-draw";
import type { Size } from "../../tree-geometry";
import { drawTree } from "./tree-draw";

/** An offscreen canvas with the base layer of the tree. */
interface BaseLayer {
  readonly canvas: HTMLCanvasElement;
  readonly ctx: CanvasRenderingContext2D;
  /** The base state of the last base draw. A new state draws the base again. */
  drawn: object | undefined;
  ratio: number;
}

/** One frame of the tree canvas. */
interface TreeFrame {
  readonly state: DrawState;
  /** Changes when, and only when, the base layer must draw again. */
  readonly base: object;
  /** The device pixels for each CSS pixel. */
  readonly ratio: number;
}

/**
 * Sets the backing store size of the canvas in device pixels. It changes only when the size
 * changes: each assignment reallocates the backing store, which is slow on `WebKit`.
 */
function resizeBackingStore(canvas: HTMLCanvasElement, size: Size, ratio: number): void {
  const width = Math.round(size.width * ratio);
  const height = Math.round(size.height * ratio);
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
}

/** A new offscreen base layer. Undefined when the browser gives no 2D context. */
function createBaseLayer(): BaseLayer | undefined {
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (ctx === null) {
    return undefined;
  }
  return { canvas, ctx, drawn: undefined, ratio: 0 };
}

function refreshBaseLayer(layer: BaseLayer, frame: TreeFrame): void {
  if (layer.drawn === frame.base && layer.ratio === frame.ratio) {
    return;
  }
  resizeBackingStore(layer.canvas, frame.state.size, frame.ratio);
  layer.ctx.setTransform(frame.ratio, 0, 0, frame.ratio, 0, 0);
  drawTreeBase(layer.ctx, frame.state);
  layer.drawn = frame.base;
  layer.ratio = frame.ratio;
}

/**
 * Copies the offscreen backing store 1:1 in device pixels so fractional CSS sizes do not resample.
 */
function blitBaseLayer(
  ctx: CanvasRenderingContext2D,
  canvas: HTMLCanvasElement,
  ratio: number,
): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.drawImage(canvas, 0, 0);
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
}

/**
 * Draws a frame of the tree. With a base layer, the base draws again only when it changed, and the
 * frame copies it, then draws the hover, path, refund, search, and focus marks above it. Without a
 * base layer, the whole tree draws. The context transform must map CSS pixels to the canvas.
 */
function drawTreeFrame(
  ctx: CanvasRenderingContext2D,
  layer: BaseLayer | undefined,
  frame: TreeFrame,
): void {
  const { size } = frame.state;
  if (size.width <= 0 || size.height <= 0) {
    return;
  }
  if (layer === undefined) {
    drawTree(ctx, frame.state);
    return;
  }
  refreshBaseLayer(layer, frame);
  blitBaseLayer(ctx, layer.canvas, frame.ratio);
  drawTreeOverlay(ctx, frame.state);
}

/** Frees the backing store of the layer now, instead of when it is collected. */
function releaseBaseLayer(layer: BaseLayer | undefined): void {
  if (layer !== undefined) {
    layer.canvas.width = 0;
    layer.canvas.height = 0;
  }
}

/** The base layer of a canvas. `resolved` is true once a layer was created, or could not be. */
interface LayerSlot {
  layer: BaseLayer | undefined;
  resolved: boolean;
}

/**
 * Returns a function that draws frames of the tree on a context. It keeps an offscreen base layer
 * across frames, and frees it on unmount. Without an offscreen 2D context, as in `jsdom`, each
 * frame draws the whole tree.
 */
function useTreeFrameDrawer(): (ctx: CanvasRenderingContext2D, frame: TreeFrame) => void {
  const slotRef = useRef<LayerSlot>({ layer: undefined, resolved: false });
  useEffect(() => {
    const slot = slotRef.current;
    return (): void => {
      releaseBaseLayer(slot.layer);
      slot.layer = undefined;
      slot.resolved = false;
    };
  }, []);
  return useCallback((ctx: CanvasRenderingContext2D, frame: TreeFrame) => {
    const slot = slotRef.current;
    if (!slot.resolved) {
      slot.layer = createBaseLayer();
      slot.resolved = true;
    }
    drawTreeFrame(ctx, slot.layer, frame);
  }, []);
}

export { drawTreeFrame, resizeBackingStore, useTreeFrameDrawer };
export type { DrawState } from "./tree-draw";
