// Canvas contexts and sets are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { arcIndex, arcKey, project } from "../tree-geometry";
import type { ViewTransform } from "../tree-geometry";
import { addSegment } from "../../assets/tree-sprites/connectors/connector-segment";

/** Upstream `SPLITPERSONALITY`. */
const CLASS_START_COLOR = "#ffd62a";
const LINE_WIDTH = 4;
const NONE = 0;

interface ClassStartPathState {
  readonly graph: TreeGraphView;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly view: ViewTransform;
}

/** The edges between nodes of `nodes`. */
function classStartEdges(state: ClassStartPathState, nodes: ReadonlySet<number>): Path2D {
  const arcs = arcIndex(state.graph);
  const path = new Path2D();
  for (const [fromId, toId] of state.graph.edges) {
    const from = state.nodeById.get(fromId);
    const to = state.nodeById.get(toId);
    if (from !== undefined && to !== undefined && nodes.has(fromId) && nodes.has(toId)) {
      const ends = { from: project(state.view, from), to: project(state.view, to) };
      addSegment(path, ends, arcs.get(arcKey(fromId, toId)), state.view);
    }
  }
  return path;
}

/**
 * Draws the edges from each Split Personality socket to the class start, as upstream colors their
 * connectors. `nodes` are the nodes between them.
 */
function drawClassStartPath(
  ctx: CanvasRenderingContext2D,
  state: ClassStartPathState,
  nodes: ReadonlySet<number>,
): void {
  if (nodes.size === NONE) {
    return;
  }
  ctx.strokeStyle = CLASS_START_COLOR;
  ctx.lineWidth = LINE_WIDTH;
  ctx.stroke(classStartEdges(state, nodes));
}

export { CLASS_START_COLOR, drawClassStartPath };
