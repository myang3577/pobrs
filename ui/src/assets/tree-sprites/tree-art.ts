// Node sets are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types, unicorn/no-null */

import type { FixedJewelRadii, SocketRadius } from "../../tree/draw/radius/jewel-radius";
import type {
  Game,
  GameAssetManifest,
  JewelItemView,
  TreeJewelSocketView,
  TreeNodeKind,
} from "../../backend/types";
import { createContext, useContext, useMemo, useSyncExternalStore } from "react";
import type { JewelRadiusHighlight } from "../../backend/tree-annotations";
import { NODE_RADIUS } from "../../tree/tree-geometry";
import { SPRITE_NODE_RADII } from "./nodes/node-sprites";
import type { TreeSprites } from "./sprite-art";
import { assetVersion } from "../asset-url";
import { socketRadii } from "../../tree/draw/radius/jewel-radius";
import { spriteSheets } from "../sprite-sheets";
import { treeSpritesFor } from "./sprite-art";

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
  readonly fixedRadii?: FixedJewelRadii | undefined;
  readonly items: readonly JewelItemView[];
  readonly sockets: readonly TreeJewelSocketView[];
}

/** The radius of the jewel in each socket. The evaluated `radii` win over the jewel text. */
function useJewelRadii(
  game: Game,
  jewels: TreeJewels,
  radii: readonly JewelRadiusHighlight[] | undefined,
): ReadonlyMap<number, SocketRadius> {
  const { clusterSockets, fixedRadii, items, sockets } = jewels;
  return useMemo(
    () => socketRadii(game, { clusterSockets, fixedRadii, items, sockets }, radii),
    [game, clusterSockets, fixedRadii, items, sockets, radii],
  );
}

/** Active node hit radii and hidden class-start skipping for pointer hit-testing. */
function useTreeHitOptions(game: Game): {
  readonly nodeRadii: Readonly<Record<TreeNodeKind, number>>;
  readonly skipHiddenClassStarts: boolean;
} {
  const { manifest } = useContext(TreeArtContext);
  if (manifest?.game === game) {
    return {
      nodeRadii: SPRITE_NODE_RADII[game],
      skipHiddenClassStarts: game === "poe2",
    };
  }
  return { nodeRadii: NODE_RADIUS, skipHiddenClassStarts: false };
}

/**
 * The sprites of the game and of the version of the tree, and a version that changes when a sheet
 * finishes loading, so the tree redraws with the new art. A tree version without exported art
 * draws plain shapes.
 */
function useTreeSprites(
  game: Game,
  treeVersion: string,
  art: Pick<TreeArt, "assetVersion" | "manifest">,
): { readonly sprites: TreeSprites | undefined; readonly sheetVersion: number } {
  const sheetVersion = useSyncExternalStore(spriteSheets.subscribe, spriteSheets.version);
  const { manifest } = art;
  const sheetToken = art.assetVersion;
  const sprites = useMemo(
    (): TreeSprites | undefined =>
      treeSpritesFor(game, manifest, treeVersion, (path) =>
        spriteSheets.get(game, path, sheetToken),
      ),
    [game, manifest, sheetToken, treeVersion],
  );
  return { sheetVersion, sprites };
}

export { TreeArtContext, useJewelRadii, useTreeArt, useTreeHitOptions, useTreeSprites };
