// A segment needs its path, ends, arc, and view.
/* oxlint-disable eslint/max-params */

// Canvas paths are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Point, ViewTransform } from "../../../tree/tree-geometry";
import { arcSweep, project } from "../../../tree/tree-geometry";
import type { TreeArcView } from "../../../backend/types";

/** Adds the edge as a straight line, or as an arc of the orbit when `arc` is set. */
function addSegment(
  path: Path2D,
  ends: { readonly from: Point; readonly to: Point },
  arc: TreeArcView | undefined,
  view: ViewTransform,
): void {
  const { from, to } = ends;
  path.moveTo(from.x, from.y);
  if (arc === undefined) {
    path.lineTo(to.x, to.y);
    return;
  }
  const center = project(view, arc);
  const sweep = arcSweep(center, from, to);
  path.arc(
    center.x,
    center.y,
    arc.radius * view.scale,
    sweep.startAngle,
    sweep.endAngle,
    sweep.anticlockwise,
  );
}

export { addSegment };
