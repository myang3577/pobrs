// Canvas helpers take the context, the geometry, and the style.
/* oxlint-disable eslint/max-params */

import type { Point, Size, ViewTransform } from "../../tree-geometry";
import type { TreeArcView, TreeNodeView } from "../../../backend/types";
import { project } from "../../tree-geometry";

/**
 * Whether an edge crosses between the main tree and an ascendancy, or between two ascendancies.
 * Matches upstream `PassiveTree.lua`, which leaves ascendancies visually disconnected from the
 * main tree even when a logical graph edge exists (class starts or cross-tree notable jumps).
 */
function isCrossAscendancyEdge(from: TreeNodeView, to: TreeNodeView): boolean {
  return from.ascendancy !== to.ascendancy || from.ascendancy_name !== to.ascendancy_name;
}

/** Edges are stroked up to this wide, so an edge on the border still shows. */
const STROKE_MARGIN = 3;

function overlapsCanvas(
  [minX, minY, maxX, maxY]: readonly [number, number, number, number],
  size: Size,
): boolean {
  return (
    maxX >= -STROKE_MARGIN &&
    maxY >= -STROKE_MARGIN &&
    minX <= size.width + STROKE_MARGIN &&
    minY <= size.height + STROKE_MARGIN
  );
}

/**
 * Whether an edge can reach the canvas. `ends` are the projected ends. A straight edge uses the
 * box of its two ends. An arc uses the box of its whole orbit circle: the middle of a large arc
 * can cross the canvas while both ends are far outside. The box is not exact, but it never hides
 * a visible edge.
 */
function isEdgeVisible(
  ends: { readonly from: Point; readonly to: Point },
  arc: TreeArcView | undefined,
  view: ViewTransform,
  size: Size,
): boolean {
  if (arc !== undefined) {
    const center = project(view, arc);
    const radius = arc.radius * view.scale;
    return overlapsCanvas(
      [center.x - radius, center.y - radius, center.x + radius, center.y + radius],
      size,
    );
  }
  const { from, to } = ends;
  return overlapsCanvas(
    [
      Math.min(from.x, to.x),
      Math.min(from.y, to.y),
      Math.max(from.x, to.x),
      Math.max(from.y, to.y),
    ],
    size,
  );
}

export { isCrossAscendancyEdge, isEdgeVisible };
