// Node sets are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types, unicorn/no-null */

import type {
  Game,
  GameAssetManifest,
  JewelItemView,
  TreeJewelSocketView,
  TreeNodeKind,
} from "../../backend/types";
import { createContext, useContext, useMemo } from "react";
import type { JewelRadius } from "../../tree/draw/jewel-radius";
import type { JewelRadiusHighlight } from "../../backend/tree-annotations";
import { NODE_RADIUS } from "../../tree/tree-geometry";
import { SPRITE_MIN_SCALE } from "./sprite-art";
import { SPRITE_NODE_RADII } from "./node-sprites";
import { assetVersion } from "../asset-url";
import { socketRadii } from "../../tree/draw/jewel-radius";

/** What the tree sprites draw with. The tab provides it to the canvas below it. */
interface TreeArt {
  /** The visual assets of the active game. The tree draws plain shapes without them. */
  readonly manifest: GameAssetManifest | undefined;
  /** Cache-busting version token for exported sheets and images. */
  readonly assetVersion: string | undefined;
  /** The item text of the jewel in each socket, by node ID. It picks the socket art. */
  readonly socketJewels: ReadonlyMap<number, string>;
  /** Active build base class name (for example `"Monk"` or `"Warrior"` in `PoE` 2). */
  readonly className: string | null;
  /** Active build ascendancy name, or `null` when unascended. */
  readonly ascendancyName: string | null;
}

const NO_TREE_ART: TreeArt = {
  ascendancyName: null,
  assetVersion: undefined,
  className: null,
  manifest: undefined,
  socketJewels: new Map(),
};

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

interface TreeArtInput {
  readonly manifest: GameAssetManifest | undefined;
  readonly assetRevision?: number | undefined;
  readonly sockets: readonly TreeJewelSocketView[];
  readonly items: readonly JewelItemView[];
  readonly className?: string | null | undefined;
  readonly ascendancyName?: string | null | undefined;
}

/** The tree art of the manifest, active class, and socketed jewels. */
function useTreeArt({
  manifest,
  assetRevision,
  sockets,
  items,
  className = null,
  ascendancyName = null,
}: TreeArtInput): TreeArt {
  const version = assetVersion(manifest, assetRevision);
  return useMemo(
    () => ({
      ascendancyName,
      assetVersion: version,
      className,
      manifest,
      socketJewels: jewelTextBySocket(sockets, items),
    }),
    [ascendancyName, className, items, manifest, sockets, version],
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

/** Active node hit radii in tree units (sprite radii when sprites draw, else `NODE_RADIUS`). */
function useTreeNodeRadii(game: Game, scale: number): Readonly<Record<TreeNodeKind, number>> {
  const { manifest } = useContext(TreeArtContext);
  if (manifest?.game === game && scale >= SPRITE_MIN_SCALE) {
    return SPRITE_NODE_RADII[game];
  }
  return NODE_RADIUS;
}

export { TreeArtContext, useJewelRadii, useTreeArt, useTreeNodeRadii };
