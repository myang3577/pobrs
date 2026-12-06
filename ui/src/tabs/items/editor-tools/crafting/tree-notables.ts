import type { TreeGraphView, TreeNodeView } from "../../../../backend/types";

interface AnointOption {
  readonly id: number;
  readonly name: string;
  readonly stats: readonly string[];
}

function isAnointableNotable(node: TreeNodeView): boolean {
  return (
    node.kind === "notable" &&
    !node.ascendancy &&
    node.ascendancy_name === null &&
    node.name.trim() !== ""
  );
}

/** Extracts non-ascendancy notable passives from the loaded passive tree, sorted by name. */
function treeNotablesOf(tree: TreeGraphView | undefined): readonly AnointOption[] {
  if (tree === undefined) {
    return [];
  }
  const byKey = new Map<string, AnointOption>();
  for (const node of tree.nodes.filter((entry) => isAnointableNotable(entry))) {
    const key = node.name.toLowerCase();
    if (!byKey.has(key)) {
      byKey.set(key, { id: node.id, name: node.name, stats: node.stats });
    }
  }
  return [...byKey.values()].toSorted((left, right) => left.name.localeCompare(right.name));
}

export { treeNotablesOf };
export type { AnointOption };
