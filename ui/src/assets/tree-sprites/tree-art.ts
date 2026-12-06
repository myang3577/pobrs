// Node sets are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  Game,
  GameAssetManifest,
  JewelItemView,
  TreeJewelSocketView,
} from "../../backend/types";
import { createContext, useMemo } from "react";
import type { JewelRadius } from "../../tree/draw/jewel-radius";
import type { JewelRadiusHighlight } from "../../backend/tree-annotations";
import { socketRadii } from "../../tree/draw/jewel-radius";

/** What the tree sprites draw with. The tab provides it to the canvas below it. */
interface TreeArt {
  /** The visual assets of the active game. The tree draws plain shapes without them. */
  readonly manifest: GameAssetManifest | undefined;
  /** The item text of the jewel in each socket, by node ID. It picks the socket art. */
  readonly socketJewels: ReadonlyMap<number, string>;
}

const NO_TREE_ART: TreeArt = { manifest: undefined, socketJewels: new Map() };

const TreeArtContext = createContext<TreeArt>(NO_TREE_ART);

/** The item text of the jewel in each socket, by node ID. */
function jewelTextBySocket(
  sockets: readonly TreeJewelSocketView[],
  items: readonly JewelItemView[],
): ReadonlyMap<number, string> {
  const textById = new Map(items.map((item) => [item.id, `${item.title}\n${item.raw}`]));
  const bySocket = new Map<number, string>();
  for (const socket of sockets) {
    const text = textById.get(socket.item_id ?? Number.NaN);
    if (text !== undefined) {
      bySocket.set(socket.node_id, text);
    }
  }
  return bySocket;
}

/** The tree art of the manifest and the socketed jewels. */
function useTreeArt(
  manifest: GameAssetManifest | undefined,
  sockets: readonly TreeJewelSocketView[],
  items: readonly JewelItemView[],
): TreeArt {
  return useMemo(
    () => ({ manifest, socketJewels: jewelTextBySocket(sockets, items) }),
    [manifest, sockets, items],
  );
}

/** The jewels of the tree: the sockets, the jewel items, and the mounted cluster sockets. */
interface TreeJewels {
  readonly clusterSockets: ReadonlySet<number>;
  readonly items: readonly JewelItemView[];
  readonly sockets: readonly TreeJewelSocketView[];
}

/** The radius of the jewel in each socket. The evaluated `radii` win over the jewel text. */
function useJewelRadii(
  game: Game,
  jewels: TreeJewels,
  radii: readonly JewelRadiusHighlight[] | undefined,
): ReadonlyMap<number, JewelRadius> {
  const { clusterSockets, items, sockets } = jewels;
  return useMemo(
    () => socketRadii(game, { clusterSockets, items, sockets }, radii),
    [game, clusterSockets, items, sockets, radii],
  );
}

export { TreeArtContext, useJewelRadii, useTreeArt };
