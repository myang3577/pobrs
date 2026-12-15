// Canvas contexts and node sets are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { COLORS, drawMatches, drawNode, drawTreeBody } from "./tree-draw";
import { drawJewelLayer, withSpriteRadii } from "../../../assets/tree-sprites/sprite-pass";
import type { DrawState } from "./tree-draw";
import type { TreeNodeView } from "../../../backend/types";
import { drawHoverAnnotations } from "../annotations";
import { drawPathEdges } from "../../../assets/tree-sprites/connectors/connector-pass";
import { drawPowerFocus } from "../node-power";
import { drawRefundNodes } from "../refund";
import { hoveredNameNodes } from "../../../assets/tree-sprites/nodes/node-pass";

const NO_IDS: ReadonlySet<number> = new Set();

/** The state without the marks of hover, path, refund, search, and focus. */
function baseStateOf(state: DrawState): DrawState {
  return {
    ...state,
    currentMatchId: undefined,
    focusedId: undefined,
    hoverId: undefined,
    matches: NO_IDS,
    path: NO_IDS,
    pathStart: undefined,
    refund: undefined,
  };
}

/**
 * Draws the base layer: the whole tree without the jewel rings, which turn, and the marks of
 * hover, path, refund, search, and focus. It changes only when the tree, the build, or the view
 * changes.
 */
function drawTreeBase(ctx: CanvasRenderingContext2D, state: DrawState): void {
  drawTreeBody(ctx, baseStateOf(state));
}

/**
 * The nodes that the overlay draws again: the path, the ends of its edges, the hover, and the
 * nodes with the name of the hover, whose icons it changes.
 */
function interactiveIds(state: DrawState, ends: ReadonlySet<number>): ReadonlySet<number> {
  const named = hoveredNameNodes(state).map((node) => node.id);
  const ids = new Set([...state.path, ...ends, ...named]);
  if (state.hoverId !== undefined) {
    ids.add(state.hoverId);
  }
  return ids;
}

function interactiveNodes(state: DrawState, ends: ReadonlySet<number>): readonly TreeNodeView[] {
  const ids = interactiveIds(state, ends);
  const nodes: TreeNodeView[] = [];
  for (const id of ids) {
    const node = state.nodeById.get(id);
    if (node !== undefined && state.locked?.has(id) !== true) {
      nodes.push(node);
    }
  }
  return nodes;
}

/**
 * Draws the jewel rings and the marks of hover, path, refund, search, and focus above a copy of
 * the base layer. Only the nodes and edges that these marks change are drawn again, so a hover
 * or a turn of the rings is fast.
 */
function drawTreeOverlay(ctx: CanvasRenderingContext2D, drawn: DrawState): void {
  const state = withSpriteRadii(drawn);
  const ends = drawPathEdges(ctx, state, COLORS);
  for (const node of interactiveNodes(state, ends)) {
    drawNode(ctx, state, node);
  }
  drawJewelLayer(ctx, state);
  drawHoverAnnotations(ctx, state);
  drawRefundNodes(ctx, state);
  drawMatches(ctx, state);
  drawPowerFocus(ctx, state);
}

export { drawTreeBase, drawTreeOverlay };
