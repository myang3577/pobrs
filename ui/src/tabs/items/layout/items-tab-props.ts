import type {
  AffixQuery,
  AnointRankResult,
  BaseItemOption,
  BuildView,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  Game,
  ItemAffixPool,
  RankAnointsInput,
  RareItemOption,
  RuneOption,
  TreeGraphView,
  UniqueItemOption,
} from "../../../backend/types";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import type { SharedItemQueries } from "../pool/shared/use-shared-items";
import type { SharedSetQueries } from "../../sets/shared/use-shared-item-sets";
import type { Workbench } from "../../../state/use-workbench";

/** The tree data that the passive tree socket rows of the Items tab draw. */
type TreeSlotTools = Pick<
  Workbench,
  "assetManifest" | "assetRevision" | "exportActiveTreeUrl" | "listTreeSpecRows" | "tree"
>;

/** Props of the Items tab. */
interface ItemsTabProps {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly tree?: TreeGraphView | undefined;
  readonly treeTools: TreeSlotTools;
  readonly edits: BuildEdits;
  readonly sharedItems: SharedItemQueries & SharedSetQueries;
  readonly availableItemAffixes?:
    | ((itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>)
    | undefined;
  readonly clusterJewelCatalog?: (() => Promise<ClusterJewelCatalog>) | undefined;
  readonly clusterJewelAffixes?:
    | ((baseName: string, skillId: string) => Promise<ClusterJewelAffixPool>)
    | undefined;
  readonly listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  readonly listRunes: (game: Game) => Promise<readonly RuneOption[]>;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  readonly rankAnoints?: ((input: RankAnointsInput) => Promise<AnointRankResult>) | undefined;
  readonly listRares: (game: Game) => Promise<readonly RareItemOption[]>;
}

export type { ItemsTabProps, TreeSlotTools };
