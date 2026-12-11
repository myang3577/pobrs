import type { NodeOverrideView, TreeGraphView, TreeNodeView } from "../../backend/types";

const NONE = 0;

function overriddenNode(node: TreeNodeView, override: NodeOverrideView): TreeNodeView {
  return {
    ...node,
    name: override.name,
    replaced: true,
    stats: override.stats,
    ...(override.icon !== null && {
      active_icon: override.icon,
      icon: override.icon,
      inactive_icon: override.icon,
    }),
    ...(override.active_effect_image !== null && {
      active_effect_image: override.active_effect_image,
    }),
  };
}

/** The tree with the text and art of the choices that the user made on its nodes. */
function applyNodeOverrides(
  tree: TreeGraphView,
  overrides: readonly NodeOverrideView[] | undefined,
): TreeGraphView {
  if (overrides === undefined || overrides.length === NONE) {
    return tree;
  }
  const byId = new Map(overrides.map((override) => [override.node_id, override]));
  return {
    ...tree,
    nodes: tree.nodes.map((node) => {
      const override = byId.get(node.id);
      if (override === undefined) {
        return node;
      }
      return overriddenNode(node, override);
    }),
  };
}

export { applyNodeOverrides };
