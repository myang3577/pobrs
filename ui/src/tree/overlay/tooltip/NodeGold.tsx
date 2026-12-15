// One node and zero gold read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";
import type { NodeDiffPreview } from "../../../backend/types";

/** Upstream charges five times the gold for an ascendancy node. */
const ASCENDANCY_GOLD_FACTOR = 5;

function goldFactorOf(ascendancy: boolean): number {
  if (ascendancy) {
    return ASCENDANCY_GOLD_FACTOR;
  }
  return 1;
}

function formatGold(gold: number): string {
  return gold.toLocaleString("en-US");
}

interface NodeGoldProps {
  /** The change of removing the node and its dependents. No gold shows for an allocation. */
  readonly preview: NodeDiffPreview | undefined;
  /** The gold to refund one passive point at the character level. */
  readonly goldPerPoint: number | undefined;
  readonly ascendancy: boolean;
}

/** The gold to unallocate the node and the nodes that depend on it, like upstream. */
function NodeGold(props: NodeGoldProps): JSX.Element | undefined {
  const { goldPerPoint, preview } = props;
  // Without game data, the price is zero and upstream has no line.
  if (
    preview === undefined ||
    preview.allocated ||
    goldPerPoint === undefined ||
    goldPerPoint === 0
  ) {
    return undefined;
  }
  const count = preview.removed_nodes.length;
  const price = count * goldPerPoint * goldFactorOf(props.ascendancy);
  const gold = <span className="gold-text">{formatGold(price)} Gold</span>;
  if (count <= 1) {
    return <div className="tree-tooltip-gold">{gold} required to unallocate this node</div>;
  }
  return (
    <div className="tree-tooltip-gold">
      <div>{count} points gained from unallocating these nodes</div>
      <div>{gold} required to unallocate these nodes</div>
    </div>
  );
}

export { NodeGold };
