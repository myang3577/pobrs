// The jewel that a compared build of the Compare tab has in the hovered socket.

import type { JewelItemView, TreeJewelSocketView } from "../../../../backend/types";

/** The jewels of a compared build. */
interface ComparedJewels {
  readonly sockets: readonly TreeJewelSocketView[];
  readonly items: readonly JewelItemView[];
}

/** A socket that the compared build allocates, and its jewel. `jewel` is absent when empty. */
interface ComparedSocket {
  readonly jewel: JewelItemView | undefined;
}

/** The socket `nodeId` of the compared build. `undefined` when it does not allocate it. */
function comparedSocket(
  nodeId: number,
  jewels: ComparedJewels | undefined,
): ComparedSocket | undefined {
  const socket = jewels?.sockets.find((entry) => entry.node_id === nodeId);
  if (socket === undefined) {
    return undefined;
  }
  return { jewel: jewels?.items.find((item) => item.id === socket.item_id) };
}

export { comparedSocket };
export type { ComparedJewels };
