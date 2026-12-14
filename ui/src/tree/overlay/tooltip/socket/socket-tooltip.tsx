import { renderHideTips, renderStartDistance, renderWarnings } from "../node-lines";
import { ComparedJewel } from "./ComparedJewel";
import { ItemCard } from "../../../../tabs/items/card/ItemCard";
import type { JSX } from "react";
import type { JewelItemView } from "../../../../backend/types";
import { PassiveTooltipHeader } from "../../../../assets/ui-art/PassiveTooltipHeader";
import type { TreeTooltipProps } from "../tooltip-props";
import { comparedSocket } from "./compared-jewel";
import { renderSocketLines } from "../node-body";

// A right-click on an allocated socket opens the jewel picker on the tree.
const SOCKET_JEWEL_TIP = "Tip: Right click this socket to choose the jewel for this socket.";
const COMPARED_JEWEL_LABEL = "Jewel of the compared build";

function renderJewelCard(jewel: JewelItemView, label: string): JSX.Element {
  return (
    <div className="tree-tooltip-jewel">
      <ItemCard raw={jewel.raw} itemId={jewel.id} label={label} />
    </div>
  );
}

/**
 * The jewel in the socket. When the socket is empty, the jewel of the compared build without a
 * label, or else the name of the socket.
 */
function renderSocketTitle(props: TreeTooltipProps): JSX.Element {
  const { hover, socketedJewel } = props;
  if (socketedJewel !== undefined) {
    return renderJewelCard(socketedJewel, `Socketed jewel in ${hover.node.name}`);
  }
  const comparedJewel = comparedSocket(hover.node.id, props.comparedJewels)?.jewel;
  if (comparedJewel !== undefined) {
    return renderJewelCard(comparedJewel, COMPARED_JEWEL_LABEL);
  }
  return <PassiveTooltipHeader node={hover.node} allocatedMastery={false} />;
}

/** The lines under the title: the name lines of a socket without a jewel, or the start distance. */
function renderSocketDetails(props: TreeTooltipProps): JSX.Element | undefined {
  const comparedJewel = comparedSocket(props.hover.node.id, props.comparedJewels)?.jewel;
  if (props.socketedJewel === undefined && comparedJewel === undefined) {
    return renderSocketLines(props);
  }
  return renderStartDistance(props.startDistance);
}

/**
 * The tooltip of an allocated socket. Like upstream, it stops after the jewel, or after the name
 * of an empty socket: it has no stat changes, path, or gold.
 */
function renderAllocatedSocket(props: TreeTooltipProps): JSX.Element {
  const { hover, socketedJewel } = props;
  return (
    <div className="tree-tooltip">
      {renderSocketTitle(props)}
      <ComparedJewel nodeId={hover.node.id} jewels={props.comparedJewels} own={socketedJewel} />
      <div className="tree-tooltip-body">
        {renderSocketDetails(props)}
        {props.canEditJewel === true && <div className="tree-tooltip-tip">{SOCKET_JEWEL_TIP}</div>}
        {renderWarnings(props.warnings)}
        {renderHideTips(true)}
      </div>
    </div>
  );
}

/** The jewel of the compared build in a socket that the active spec does not allocate. */
function renderComparedSocket(props: TreeTooltipProps): JSX.Element | undefined {
  const jewel = comparedSocket(props.hover.node.id, props.comparedJewels)?.jewel;
  if (jewel === undefined) {
    return undefined;
  }
  return (
    <div className="tree-tooltip">
      {renderJewelCard(jewel, COMPARED_JEWEL_LABEL)}
      <div className="tree-tooltip-body">{renderHideTips(true)}</div>
    </div>
  );
}

export { renderAllocatedSocket, renderComparedSocket };
