// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { JSX } from "react";
import { OilRecipeChips } from "./OilRecipeChips";
import { ThreeSliceHeader } from "./ThreeSliceHeader";
import type { TreeNodeView } from "../../backend/types";
import { resolvePassiveHeaderKeys } from "./resolvers/passive-header-art";
import { useAssetManifest } from "./resolvers/asset-context-state";

const NONE = 0;

interface PassiveTooltipHeaderProps {
  readonly node: TreeNodeView;
  readonly allocatedMastery: boolean;
}

/**
 * Renders the passive tree tooltip header with a 3-slice PoE header bar when art is loaded. The
 * anoint or instill recipe follows the name on the title line, like upstream `Tooltip:SetRecipe`.
 */
function PassiveTooltipHeader({ node, allocatedMastery }: PassiveTooltipHeaderProps): JSX.Element {
  const { manifest } = useAssetManifest();
  const keys = resolvePassiveHeaderKeys(manifest, node, {
    allocatedMastery,
    oracle: node.unlock_ascendancy !== undefined,
  });
  return (
    <ThreeSliceHeader className="tree-tooltip-header" keys={keys}>
      <strong>{node.name}</strong>
      <span className="muted"> {node.kind}</span>
      {node.recipe !== undefined && node.recipe.length > NONE && (
        <span className="tree-tooltip-recipe" aria-label="Anoint recipe">
          <OilRecipeChips recipe={node.recipe} />
        </span>
      )}
    </ThreeSliceHeader>
  );
}

export { PassiveTooltipHeader };
