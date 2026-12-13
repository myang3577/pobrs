// The override fixtures mirror the Rust `Option::None` payloads.
/* oxlint-disable unicorn/no-null */

import type { BuildView, NodeVariantInput, NodeVariantView, TreeGraphView } from "../../types";
import { allocateNodes } from "./index";

function variantOf(tree: TreeGraphView, input: NodeVariantInput): NodeVariantView | undefined {
  const node = tree.nodes.find((entry) => entry.id === input.nodeId);
  if (node?.choice?.kind !== "variant") {
    return undefined;
  }
  return node.choice.variants.find((entry) => entry.effect_id === input.effectId);
}

/**
 * Chooses the variant of a multiple-choice variant node in the mock build. An unallocated node is
 * allocated with its path, like `set_node_variant`.
 */
function setNodeVariant(build: BuildView, input: NodeVariantInput, tree: TreeGraphView): BuildView {
  const variant = variantOf(tree, input);
  if (variant === undefined) {
    throw new Error(`node ${input.nodeId} has no variant ${input.effectId}`);
  }
  let allocated = build;
  if (!build.allocated_nodes.includes(input.nodeId)) {
    const ids = [...input.path, input.nodeId];
    allocated = allocateNodes(build, ids, { tree, weaponSet: input.mode });
  }
  return {
    ...allocated,
    node_overrides: [
      ...allocated.node_overrides.filter((entry) => entry.node_id !== input.nodeId),
      {
        active_effect_image: null,
        icon: null,
        name: variant.name,
        node_id: input.nodeId,
        stats: variant.stats,
        variant_effect_id: variant.effect_id,
      },
    ],
  };
}

export { setNodeVariant };
