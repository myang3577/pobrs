import { renderHideTips, renderStartDistance, renderWarnings } from "../node-lines";
import { ComparedJewel } from "./ComparedJewel";
import { ItemCard } from "../../../../tabs/items/card/ItemCard";
import type { JSX } from "react";
import { PassiveTooltipHeader } from "../../../../assets/ui-art/PassiveTooltipHeader";
import type { TreeTooltipProps } from "../tooltip-props";
import { comparedSocket } from "./compared-jewel";
import { renderSocketLines } from "../node-body";

// A right-click on an allocated socket opens the jewel picker on the tree.
const SOCKET_JEWEL_TIP = "Tip: Right click this socket to choose the jewel for this socket.";

/** The jewel in the socket, or the name of an empty socket. */
function renderSocketTitle(props: TreeTooltipProps): JSX.Element {
  const { hover, socketedJewel } = props;
  if (socketedJewel === undefined) {
    return <PassiveTooltipHeader node={hover.node} allocatedMastery={false} />;
  }
  return (
    <div className="tree-tooltip-jewel">
      <ItemCard
        raw={socketedJewel.raw}
        itemId={socketedJewel.id}
        label={`Socketed jewel in ${hover.node.name}`}
      />
    </div>
  );
}

/** The lines under the title: the name lines of an empty socket, or the start distance. */
function renderSocketDetails(props: TreeTooltipProps): JSX.Element | undefined {
  if (props.socketedJewel === undefined) {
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
      <div className="tree-tooltip-jewel">
        <ItemCard raw={jewel.raw} itemId={jewel.id} label="Jewel of the compared build" />
      </div>
      <div className="tree-tooltip-body">{renderHideTips(true)}</div>
    </div>
  );
}

export { renderAllocatedSocket, renderComparedSocket };
