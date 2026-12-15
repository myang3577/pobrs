import type { ComparedJewels } from "./compared-jewel";
import { ItemCard } from "../../../../tabs/items/card/ItemCard";
import type { JSX } from "react";
import type { JewelItemView } from "../../../../backend/types";
import { comparedSocket } from "./compared-jewel";

interface ComparedJewelProps {
  readonly nodeId: number;
  /** The jewels of the compared build. */
  readonly jewels: ComparedJewels | undefined;
  /** The jewel of the active build in the socket. */
  readonly own: JewelItemView | undefined;
}

/**
 * The jewel of the compared build in an allocated socket, when it is another jewel
 * (`addCompareJewelSection` of upstream `PassiveTreeView.lua`). When the active build has no jewel
 * in the socket, the title shows the compared jewel without the label, so this shows nothing.
 */
function ComparedJewel({ nodeId, jewels, own }: ComparedJewelProps): JSX.Element | undefined {
  const socket = comparedSocket(nodeId, jewels);
  if (socket === undefined) {
    return undefined;
  }
  const { jewel } = socket;
  if (jewel === undefined) {
    return <div className="tree-tooltip-tip">Compared build: (empty socket)</div>;
  }
  if (own === undefined || jewel.raw === own.raw) {
    return undefined;
  }
  return (
    <div className="tree-tooltip-jewel">
      <div className="tree-tooltip-tip">Compared build:</div>
      <ItemCard raw={jewel.raw} itemId={jewel.id} label="Jewel of the compared build" />
    </div>
  );
}

export { ComparedJewel };
