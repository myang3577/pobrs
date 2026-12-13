// Sets and maps of IDs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { NodeOverrideView, TreeGraphView, TreeNodeView } from "../../../backend/types";

const NONE = 0;

/** The chosen variant of each multiple-choice variant node, by node ID. */
function chosenVariants(
  overrides: readonly NodeOverrideView[] | undefined,
): Readonly<Record<number, number>> {
  const chosen: Record<number, number> = {};
  for (const override of overrides ?? []) {
    if (override.variant_effect_id !== undefined) {
      chosen[override.node_id] = override.variant_effect_id;
    }
  }
  return chosen;
}

/**
 * Whether a node shows: it needs no variant, or its variant node is allocated with the variant
 * that it needs. A preview node shows while its variant node has no variant
 * (`PassiveSpec:IsNodeVariantVisible`).
 */
function isVariantVisible(
  node: TreeNodeView,
  allocated: ReadonlySet<number>,
  chosen: Readonly<Record<number, number>>,
): boolean {
  const requirement = node.variant_requirement;
  if (requirement === undefined) {
    return true;
  }
  if (!allocated.has(requirement.node_id)) {
    return requirement.effect_id === null;
  }
  const effect = chosen[requirement.node_id];
  if (effect === undefined) {
    return requirement.effect_id === null;
  }
  return requirement.effect_id === effect;
}

/** Whether a node is a preview, which shows but which a build cannot allocate. */
function isVariantPreview(node: TreeNodeView): boolean {
  return node.variant_requirement !== undefined && node.variant_requirement.effect_id === null;
}

/**
 * The tree without the nodes that need a variant that the build did not choose, and without
 * their edges, as upstream draws it (`PassiveTreeView.lua`).
 */
function withVisibleVariants(
  tree: TreeGraphView,
  allocated: readonly number[],
  overrides?: readonly NodeOverrideView[],
): TreeGraphView {
  const allocatedSet = new Set(allocated);
  const chosen = chosenVariants(overrides);
  const hidden = new Set(
    tree.nodes
      .filter((node) => !isVariantVisible(node, allocatedSet, chosen))
      .map((node) => node.id),
  );
  if (hidden.size === NONE) {
    return tree;
  }
  function shown(from: number, to: number): boolean {
    return !hidden.has(from) && !hidden.has(to);
  }
  return {
    ...tree,
    ...(tree.arcs !== undefined && {
      arcs: tree.arcs.filter((arc) => shown(arc.from, arc.to)),
    }),
    edges: tree.edges.filter(([from, to]) => shown(from, to)),
    nodes: tree.nodes.filter((node) => !hidden.has(node.id)),
  };
}

export { chosenVariants, isVariantPreview, withVisibleVariants };
