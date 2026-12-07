// Cell counts and ranges read clearer with literal ones.
/* oxlint-disable eslint/no-magic-numbers */

// Maps are read-only here, but the rule does not accept `ReadonlyMap`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeNodeView } from "../../backend/types";

/** The side of a grid cell, in tree units. */
const CELL_SIZE = 400;
/** Cell coordinates stay far below this bound, so `x * stride + y` is a unique key. */
const KEY_STRIDE = 1_000_000;

/** The nodes of a tree by grid cell, as node indexes in ascending order. */
interface NodeGrid {
  readonly cells: ReadonlyMap<number, readonly number[]>;
  readonly minX: number;
  readonly maxX: number;
  readonly minY: number;
  readonly maxY: number;
}

interface CellRange {
  readonly x0: number;
  readonly x1: number;
  readonly y0: number;
  readonly y1: number;
}

const gridCache = new WeakMap<readonly TreeNodeView[], NodeGrid>();

function cellOf(value: number): number {
  return Math.floor(value / CELL_SIZE);
}

function cellKey(cellX: number, cellY: number): number {
  return cellX * KEY_STRIDE + cellY;
}

function addToCell(cells: Map<number, number[]>, key: number, index: number): void {
  const cell = cells.get(key);
  if (cell === undefined) {
    cells.set(key, [index]);
  } else {
    cell.push(index);
  }
}

function buildGrid(nodes: readonly TreeNodeView[]): NodeGrid {
  const cells = new Map<number, number[]>();
  const xs = nodes.map((node) => cellOf(node.x));
  const ys = nodes.map((node) => cellOf(node.y));
  for (const [index, cellX] of xs.entries()) {
    addToCell(cells, cellKey(cellX, ys[index] ?? 0), index);
  }
  return {
    cells,
    maxX: Math.max(...xs),
    maxY: Math.max(...ys),
    minX: Math.min(...xs),
    minY: Math.min(...ys),
  };
}

/** The grid of the nodes. It is built once for each node list. */
function nodeGridOf(nodes: readonly TreeNodeView[]): NodeGrid {
  let grid = gridCache.get(nodes);
  if (grid === undefined) {
    grid = buildGrid(nodes);
    gridCache.set(nodes, grid);
  }
  return grid;
}

/** The cells within `reach` of the point on each axis, clamped to the cells of the grid. */
function cellRange(
  grid: NodeGrid,
  world: { readonly x: number; readonly y: number },
  reach: number,
): CellRange {
  return {
    x0: Math.max(grid.minX, cellOf(world.x - reach)),
    x1: Math.min(grid.maxX, cellOf(world.x + reach)),
    y0: Math.max(grid.minY, cellOf(world.y - reach)),
    y1: Math.min(grid.maxY, cellOf(world.y + reach)),
  };
}

function collectCells(grid: NodeGrid, range: CellRange): readonly number[] {
  const indexes: number[] = [];
  for (let cellX = range.x0; cellX <= range.x1; cellX += 1) {
    for (let cellY = range.y0; cellY <= range.y1; cellY += 1) {
      indexes.push(...(grid.cells.get(cellKey(cellX, cellY)) ?? []));
    }
  }
  return indexes.toSorted((left, right) => left - right);
}

/**
 * The indexes of the nodes within `reach` tree units of the point on each axis, and maybe some
 * more, in ascending order. Undefined when the range covers more cells than the grid has nodes in:
 * then a scan of all nodes is faster.
 */
function nodesNear(
  nodes: readonly TreeNodeView[],
  world: { readonly x: number; readonly y: number },
  reach: number,
): readonly number[] | undefined {
  const grid = nodeGridOf(nodes);
  const range = cellRange(grid, world, reach);
  const span = (range.x1 - range.x0 + 1) * (range.y1 - range.y0 + 1);
  if (span > grid.cells.size) {
    return undefined;
  }
  return collectCells(grid, range);
}

export { nodesNear };
