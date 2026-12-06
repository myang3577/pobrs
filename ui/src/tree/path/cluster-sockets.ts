// PoE 1 expansion socket node IDs and size tiers match crates/pob-poe1/src/calc/cluster/sockets.rs.
/* oxlint-disable eslint/no-magic-numbers */

import type { TreeJewelSocketView } from "../../backend/types";

type ClusterSizeIndex = 0 | 1 | 2;

const EXPANSION_SOCKET_SIZES: ReadonlyMap<number, ClusterSizeIndex> = new Map([
  // Small (size 0)
  [2311, 0],
  [3109, 0],
  [9797, 0],
  [11_150, 0],
  [12_161, 0],
  [12_613, 0],
  [14_993, 0],
  [16_218, 0],
  [18_436, 0],
  [22_748, 0],
  [23_984, 0],
  [24_970, 0],
  [36_931, 0],
  [41_876, 0],
  [51_198, 0],
  [59_585, 0],
  [61_305, 0],
  [61_666, 0],
  // Medium (size 1)
  [6910, 1],
  [9408, 1],
  [10_532, 1],
  [13_170, 1],
  [17_219, 1],
  [22_994, 1],
  [23_756, 1],
  [29_712, 1],
  [33_753, 1],
  [40_400, 1],
  [44_169, 1],
  [46_393, 1],
  [46_519, 1],
  [48_679, 1],
  [49_080, 1],
  [49_684, 1],
  [61_288, 1],
  [64_583, 1],
  // Large (size 2)
  [2491, 2],
  [7960, 2],
  [21_984, 2],
  [32_763, 2],
  [46_882, 2],
  [55_190, 2],
]);

const SOCKET_NAME_SIZES: Readonly<Record<string, ClusterSizeIndex>> = {
  "large jewel socket": 2,
  "medium jewel socket": 1,
  "small jewel socket": 0,
};

function clusterSizeIndex(sizeOrBase: string | undefined): ClusterSizeIndex | undefined {
  if (sizeOrBase === undefined) {
    return undefined;
  }
  const lower = sizeOrBase.trim().toLowerCase();
  if (lower === "small" || lower === "small cluster jewel") {
    return 0;
  }
  if (lower === "medium" || lower === "medium cluster jewel") {
    return 1;
  }
  if (lower === "large" || lower === "large cluster jewel") {
    return 2;
  }
  return undefined;
}

/** Returns the maximum cluster size index (`0` = Small, `1` = Medium, `2` = Large) for a socket. */
function expansionSocketSize(
  socket: Pick<TreeJewelSocketView, "node_id" | "node_name">,
): ClusterSizeIndex | undefined {
  const byId = EXPANSION_SOCKET_SIZES.get(socket.node_id);
  if (byId !== undefined) {
    return byId;
  }
  return SOCKET_NAME_SIZES[socket.node_name.trim().toLowerCase()];
}

/** Whether `socket` is an expansion jewel socket that can hold a cluster jewel of `clusterSize`. */
function isCompatibleClusterSocket(
  socket: Pick<TreeJewelSocketView, "node_id" | "node_name">,
  clusterSize: string | undefined,
): boolean {
  const required = clusterSizeIndex(clusterSize);
  const available = expansionSocketSize(socket);
  return required !== undefined && available !== undefined && available >= required;
}

/** Filters allocated tree jewel sockets to those compatible with `clusterSize`. */
function compatibleClusterSockets(
  sockets: readonly TreeJewelSocketView[],
  clusterSize: string | undefined,
): readonly TreeJewelSocketView[] {
  return sockets.filter((socket) => isCompatibleClusterSocket(socket, clusterSize));
}

export { compatibleClusterSockets, isCompatibleClusterSocket };
