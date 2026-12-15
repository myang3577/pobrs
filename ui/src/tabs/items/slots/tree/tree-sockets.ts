import { CLUSTER_NODE_ID_MIN } from "../../../../tree/draw/radius/jewel-radius";
import type { TreeJewelSocketView } from "../../../../backend/types";

/**
 * The jewel sockets that get a "Socket #N:" row: upstream makes the rows only from the socket nodes
 * of the base tree. Cluster jewel sockets without a node of the base tree have synthetic node IDs.
 */
function itemsTabSockets(sockets: readonly TreeJewelSocketView[]): readonly TreeJewelSocketView[] {
  return sockets.filter((socket) => socket.node_id < CLUSTER_NODE_ID_MIN);
}

export { itemsTabSockets };
