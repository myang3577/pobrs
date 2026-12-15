import type { TreeGraphView, TreeNodeView } from "../../../backend/types";
import type { Tint } from "../tint";
import { UNSEEN_PATH_ID } from "../../../tree/path/locked-nodes";

/** What the tints of the connectors depend on. A part of the tree draw state. */
interface ConnectorTintState {
  readonly graph: TreeGraphView;
  /** The ascendancy of the build, by its name. */
  readonly ascendancyName?: string | null | undefined;
  /**
   * The pointer is on the unallocated Unseen Path and a path reaches it. Upstream then draws the
   * frames and connectors of the nodes that it unlocks green.
   */
  readonly unseenPathTint?: boolean | undefined;
}

/** The tint of the connector between two nodes. Untinted when `undefined`. */
type EdgeTint = (from: TreeNodeView, to: TreeNodeView) => Tint | undefined;

/** Whether the Unseen Path unlocks the node: it is in the upstream `depends` of node 5571. */
function isUnlockedByUnseenPath(node: TreeNodeView): boolean {
  return node.unlock_nodes?.includes(UNSEEN_PATH_ID) === true;
}

/**
 * The `ascendancy_name` of the nodes of the build's ascendancy (`curAscendClassBaseName`). The
 * nodes of an ascendancy that replaces another, such as Abyssal Lich, have the name of the other.
 */
function ownAscendancy(state: ConnectorTintState): string | undefined {
  const name = state.ascendancyName ?? undefined;
  const ascendancy = state.graph.ascendancies?.find((each) => each.name === name);
  return ascendancy?.node_name ?? name;
}

/**
 * The tint of each connector, as upstream `renderConnector`: green next to a node that the
 * hovered Unseen Path unlocks, and 0.75 gray in an ascendancy that is not the build's own. An edge
 * between the main tree and an ascendancy does not draw, so the ends share their ascendancy.
 */
function connectorTints(state: ConnectorTintState): EdgeTint {
  const own = ownAscendancy(state);
  const green = state.unseenPathTint === true;
  function tintOf(from: TreeNodeView, to: TreeNodeView): Tint | undefined {
    const ascendancy = from.ascendancy_name;
    if (ascendancy === own) {
      return undefined;
    }
    if (ascendancy !== null) {
      return "inactiveGray";
    }
    if (green && (isUnlockedByUnseenPath(from) || isUnlockedByUnseenPath(to))) {
      return "brightGreen";
    }
    return undefined;
  }
  return tintOf;
}

export { connectorTints, isUnlockedByUnseenPath };
export type { ConnectorTintState, EdgeTint };
