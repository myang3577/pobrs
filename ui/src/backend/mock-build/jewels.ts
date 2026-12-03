// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, TreeGraphView, TreeJewelSocketView } from "../types";

/** Keeps one socket entry per allocated jewel socket node and drops the other entries. */
function syncJewelSockets(build: BuildView, tree?: TreeGraphView): BuildView {
  if (tree === undefined) {
    return build;
  }
  const allocated = new Set(build.allocated_nodes);
  const jewel_sockets = tree.nodes
    .filter((node) => node.kind === "socket" && allocated.has(node.id))
    .map(
      (node): TreeJewelSocketView =>
        build.jewel_sockets.find((socket) => socket.node_id === node.id) ?? {
          item_id: null,
          item_title: null,
          node_id: node.id,
          node_name: node.name,
        },
    )
    .toSorted((left, right) => left.node_id - right.node_id);
  return { ...build, jewel_sockets };
}

function setTreeJewel(build: BuildView, nodeId: number, itemId: number | null): BuildView {
  if (!build.jewel_sockets.some((socket) => socket.node_id === nodeId)) {
    throw new Error(`invalid input: node ${nodeId} is not an allocated jewel socket`);
  }
  const item = build.jewel_items.find((entry) => entry.id === itemId);
  if (itemId !== null && item === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  return {
    ...build,
    jewel_sockets: build.jewel_sockets.map((socket) => {
      if (socket.node_id === nodeId) {
        return { ...socket, item_id: itemId, item_title: item?.title ?? null };
      }
      // An item sits in one socket, so it leaves the socket it was in.
      if (itemId !== null && socket.item_id === itemId) {
        return { ...socket, item_id: null, item_title: null };
      }
      return socket;
    }),
  };
}

/** The raw text of the jewels in the sockets. */
function socketedJewelTexts(build: BuildView): readonly string[] {
  return build.jewel_sockets.flatMap((socket) => {
    const item = build.jewel_items.find((entry) => entry.id === socket.item_id);
    if (item === undefined) {
      return [];
    }
    return [item.raw];
  });
}

export { setTreeJewel, socketedJewelTexts, syncJewelSockets };
