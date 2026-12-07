// Canvas helpers take the context, the geometry, and the style.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Size, ViewTransform } from "../tree-geometry";
import type { TreeNodeView } from "../../backend/types";
import { project } from "../tree-geometry";

/** An ascendancy name at the centroid of its nodes, in tree units. */
interface AscendancyLabel {
  readonly name: string;
  readonly x: number;
  readonly y: number;
}

interface Sum {
  readonly count: number;
  readonly x: number;
  readonly y: number;
}

function computeLabels(nodes: readonly TreeNodeView[]): readonly AscendancyLabel[] {
  const sums = new Map<string, Sum>();
  for (const node of nodes) {
    if (node.ascendancy_name !== null) {
      const sum = sums.get(node.ascendancy_name) ?? { count: 0, x: 0, y: 0 };
      sums.set(node.ascendancy_name, {
        count: sum.count + 1,
        x: sum.x + node.x,
        y: sum.y + node.y,
      });
    }
  }
  return [...sums].map(([name, sum]: readonly [string, Sum]) => ({
    name,
    x: sum.x / sum.count,
    y: sum.y / sum.count,
  }));
}

const labelCache = new WeakMap<readonly TreeNodeView[], readonly AscendancyLabel[]>();

/** The kept labels of the last set of active ascendancies, for each node list. */
const keptCache = new WeakMap<
  readonly TreeNodeView[],
  { readonly active: string; readonly labels: readonly AscendancyLabel[] }
>();

/** The labels of all ascendancies. They are computed once for each node list. */
function allLabels(nodes: readonly TreeNodeView[]): readonly AscendancyLabel[] {
  let labels = labelCache.get(nodes);
  if (labels === undefined) {
    labels = computeLabels(nodes);
    labelCache.set(nodes, labels);
  }
  return labels;
}

/** Centroids closer than this, in tree units, would draw their names over each other. */
const OVERLAP_DISTANCE = 150;

/** The names of the ascendancies that have an allocated node. */
function activeAscendancies(
  allocated: ReadonlySet<number>,
  nodeById: ReadonlyMap<number, TreeNodeView>,
): ReadonlySet<string> {
  const names = new Set<string>();
  for (const id of allocated) {
    const name = nodeById.get(id)?.ascendancy_name;
    if (name !== null && name !== undefined) {
      names.add(name);
    }
  }
  return names;
}

function overlaps(left: AscendancyLabel, right: AscendancyLabel): boolean {
  return Math.hypot(left.x - right.x, left.y - right.y) < OVERLAP_DISTANCE;
}

/**
 * Keeps one name of each group of overlapping names. The `PoE` 2 tree has replacement
 * ascendancies, such as `Lich` and `Abyssal Lich`, that share a centroid. An active ascendancy
 * wins, then the shorter (base) name, then the first-seen one.
 */
function dropOverlapping(
  labels: readonly AscendancyLabel[],
  active: ReadonlySet<string>,
): readonly AscendancyLabel[] {
  const ranked = labels.toSorted(
    (left, right) =>
      Number(active.has(right.name)) - Number(active.has(left.name)) ||
      left.name.length - right.name.length,
  );
  const kept: AscendancyLabel[] = [];
  for (const label of ranked) {
    if (!kept.some((other) => overlaps(other, label))) {
      kept.push(label);
    }
  }
  return labels.filter((label) => kept.includes(label));
}

/**
 * The name and the centroid of the nodes of each ascendancy, in first-seen order. Of overlapping
 * names, only one stays: the name of an `active` ascendancy, else the shorter one.
 */
function ascendancyLabels(
  nodes: readonly TreeNodeView[],
  active: ReadonlySet<string>,
): readonly AscendancyLabel[] {
  const key = [...active].toSorted().join("\n");
  const kept = keptCache.get(nodes);
  if (kept?.active === key) {
    return kept.labels;
  }
  const result = dropOverlapping(allLabels(nodes), active);
  keptCache.set(nodes, { active: key, labels: result });
  return result;
}

const LABEL_COLOR = "rgba(200, 205, 214, 0.35)";
/** Font size in tree units, so the label scales with the ascendancy. */
const LABEL_TREE_SIZE = 90;
/** Below this pixel size the label is unreadable, so it is not drawn. */
const MIN_LABEL_PX = 9;
const MAX_LABEL_PX = 28;

function insideCanvas(at: { readonly x: number; readonly y: number }, size: Size): boolean {
  return at.x >= 0 && at.y >= 0 && at.x <= size.width && at.y <= size.height;
}

function styleLabels(ctx: CanvasRenderingContext2D, px: number): void {
  ctx.font = `600 ${px}px sans-serif`;
  ctx.fillStyle = LABEL_COLOR;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
}

/** Draws the names of the ascendancies. They draw under the nodes and the search rings. */
function drawAscendancyLabels(
  ctx: CanvasRenderingContext2D,
  labels: readonly AscendancyLabel[],
  view: ViewTransform,
  size: Size,
): void {
  const px = Math.min(MAX_LABEL_PX, LABEL_TREE_SIZE * view.scale);
  if (px < MIN_LABEL_PX) {
    return;
  }
  ctx.save();
  styleLabels(ctx, px);
  for (const label of labels) {
    const at = project(view, label);
    if (insideCanvas(at, size)) {
      ctx.fillText(label.name, at.x, at.y);
    }
  }
  ctx.restore();
}

export { activeAscendancies, ascendancyLabels, drawAscendancyLabels };
