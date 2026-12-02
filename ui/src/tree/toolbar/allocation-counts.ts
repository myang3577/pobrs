import type { TreeNodeView } from "../../backend/types";

interface AllocationCounts {
  /** Allocated passive points. Class and ascendancy start nodes cost none. */
  readonly points: number;
  /** Allocated ascendancy points. */
  readonly ascendancy: number;
}

/** Counts the allocated passive points and ascendancy points of the tree nodes. */
function countAllocation(
  nodes: readonly TreeNodeView[],
  allocated: readonly number[],
): AllocationCounts {
  const ids = new Set(allocated);
  const paid = nodes.filter((node) => ids.has(node.id) && node.kind !== "start");
  const ascendancy = paid.filter((node) => node.ascendancy).length;
  return { ascendancy, points: paid.length - ascendancy };
}

export { countAllocation };
