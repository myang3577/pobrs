import type { TreeGraphView, TreeNodeView } from "../../../../../backend/types";

interface AnointOption {
  readonly id: number;
  readonly name: string;
  readonly stats: readonly string[];
  readonly recipe?: readonly string[] | undefined;
}

function isAnointableNotable(node: TreeNodeView): boolean {
  return (
    node.kind === "notable" &&
    !node.ascendancy &&
    node.ascendancy_name === null &&
    node.name.trim() !== ""
  );
}

const EMPTY_LENGTH = 0;

function hasRecipe(node: TreeNodeView): boolean {
  return (node.recipe?.length ?? EMPTY_LENGTH) > EMPTY_LENGTH;
}

function notableCandidatesOf(nodes: readonly TreeNodeView[]): readonly TreeNodeView[] {
  const regular = nodes.filter((entry) => isAnointableNotable(entry));
  const withRecipes = regular.filter((entry) => hasRecipe(entry));
  if (withRecipes.length > EMPTY_LENGTH) {
    return withRecipes;
  }
  return regular;
}

/**
 * Extracts anointable notable passives from the loaded passive tree, sorted by name.
 * Prefers notables with an oil or emotion recipe when the tree exposes recipe metadata.
 */
function treeNotablesOf(tree: TreeGraphView | undefined): readonly AnointOption[] {
  if (tree === undefined) {
    return [];
  }
  const byKey = new Map<string, AnointOption>();
  for (const node of notableCandidatesOf(tree.nodes)) {
    const key = node.name.toLowerCase();
    if (!byKey.has(key)) {
      byKey.set(key, {
        id: node.id,
        name: node.name,
        ...(node.recipe !== undefined &&
          node.recipe.length > EMPTY_LENGTH && { recipe: node.recipe }),
        stats: node.stats,
      });
    }
  }
  return [...byKey.values()].toSorted((left, right) => left.name.localeCompare(right.name));
}

export { treeNotablesOf };
export type { AnointOption };
