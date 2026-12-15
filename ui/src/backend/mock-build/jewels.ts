// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, TreeGraphView, TreeJewelSocketView, TreeNodeView } from "../types";
import type { JewelRadius, SocketRadius } from "../../tree/draw/radius/jewel-radius";
import { fixedJewelRadii, socketRadii } from "../../tree/draw/radius/jewel-radius";
import type { JewelRadiusHighlight } from "../tree-annotations";
import { clusterSocketIds } from "../../tree/path/merge-cluster-graph";
import { getSetSnapshots } from "./sets/snapshots";
import { syncTreeSpecUsage } from "./sets/pool-sync";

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
  const updated: BuildView = {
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
  return syncTreeSpecUsage(updated, updated.active_spec, getSetSnapshots(build).tree_spec);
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

/** The nodes inside the ring around the socket, in ascending order, like the engine. */
function nodesInRing(
  nodes: readonly TreeNodeView[],
  socket: TreeNodeView,
  radius: JewelRadius,
): readonly number[] {
  return nodes
    .filter((node) => {
      const distance = Math.hypot(node.x - socket.x, node.y - socket.y);
      return (
        node.id !== socket.id &&
        node.kind !== "mastery" &&
        radius.inner <= distance &&
        distance <= radius.outer
      );
    })
    .map((node) => node.id)
    .toSorted((left, right) => left - right);
}

/**
 * The rings of the radius jewels in the sockets, like the engine gives them for an evaluated build.
 * Cluster jewel child sockets give no ring. Empty without game data.
 */
function jewelRadiusHighlights(
  build: BuildView,
  tree?: TreeGraphView,
): readonly JewelRadiusHighlight[] {
  const nodes = tree?.nodes ?? [];
  const radii = socketRadii(build.game, {
    clusterSockets: clusterSocketIds(build.cluster_graph),
    fixedRadii: fixedJewelRadii(tree?.jewel_radii),
    items: build.jewel_items,
    sockets: build.jewel_sockets,
  });
  return [...radii].flatMap((ring: readonly [number, SocketRadius]) => {
    const [socketId, radius] = ring;
    const socket = nodes.find((node) => node.id === socketId);
    if (socket === undefined) {
      return [];
    }
    const title = build.jewel_sockets.find((entry) => entry.node_id === socketId)?.item_title;
    return [
      {
        affected_nodes: nodesInRing(nodes, socket, radius),
        increased: radius.increased,
        inner_radius: radius.inner,
        item_name: title ?? "",
        outer_radius: radius.outer,
        socket_id: socketId,
      },
    ];
  });
}

export { jewelRadiusHighlights, setTreeJewel, socketedJewelTexts, syncJewelSockets };
