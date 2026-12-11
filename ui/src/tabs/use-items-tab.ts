// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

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
} from "../backend/types";
import type { SharedItemQueries, SharedItems } from "./items/pool/shared/use-shared-items";
import { useMemo, useState } from "react";
import type { BuildEdits } from "../state/use-build-edits";
import type { CharacterLimits } from "./items/uniques/unique-filters";
import { NO_SETS } from "./items/pool/list/set-names";
import type { SetNames } from "./items/pool/list/set-names";
import { equipmentSlots } from "./items/doll/slots/equipment-slots";
import { parseGearSocketSlot } from "./items/doll/slots/gear-sockets";
import { useAnointRankSettings } from "./items/editor-tools/crafting/anoint/anoint-rank-settings";
import { useGameList } from "./use-game-list";
import { useSharedItems } from "./items/pool/shared/use-shared-items";

interface ItemsTabProps {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly tree?: TreeGraphView | undefined;
  readonly edits: BuildEdits;
  readonly sharedItems: SharedItemQueries;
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

/** `slot` when the build can use it. */
function selectableSlot(slot: string, slots: readonly string[]): string | undefined {
  if (slots.includes(parseGearSocketSlot(slot)?.parent ?? slot)) {
    return slot;
  }
  return undefined;
}

function selectedSlotState(
  build: BuildView | undefined,
  slot: string,
  game: Game,
): {
  readonly equipmentSlots: readonly string[];
  readonly allItems: BuildView["all_items"];
  readonly characterRunes: BuildView["character_runes"];
  readonly items: BuildView["items"];
  readonly selected: BuildView["items"][number] | undefined;
  readonly selectedBuildItem: BuildView["all_items"][number] | undefined;
  readonly selectedSlot: string;
} {
  const slots = equipmentSlots(game, build);
  // An item in a slot that the build cannot use stays in the build, and the list of all items shows
  // It.
  const items = (build?.items ?? []).filter(
    (item) => selectableSlot(item.slot, slots) !== undefined,
  );
  const allItems = build?.all_items ?? [];
  const selectedSlot = selectableSlot(slot, slots) ?? items[0]?.slot ?? slots[0] ?? "";
  const selected = items.find((item) => item.slot === selectedSlot);
  const selectedBuildItem = allItems.find((entry) => entry.id === selected?.id);
  const characterRunes = build?.character_runes ?? [];
  return {
    allItems,
    characterRunes,
    equipmentSlots: slots,
    items,
    selected,
    selectedBuildItem,
    selectedSlot,
  };
}

function clusterCrafterProps(
  catalog: (() => Promise<ClusterJewelCatalog>) | undefined,
  affixes: ((baseName: string, skillId: string) => Promise<ClusterJewelAffixPool>) | undefined,
  handleCraftClusterJewel: BuildEdits["handleCraftClusterJewel"],
):
  | {
      readonly clusterJewelAffixes: (
        baseName: string,
        skillId: string,
      ) => Promise<ClusterJewelAffixPool>;
      readonly clusterJewelCatalog: () => Promise<ClusterJewelCatalog>;
      readonly handleCraftClusterJewel: BuildEdits["handleCraftClusterJewel"];
    }
  | undefined {
  if (catalog === undefined || affixes === undefined) {
    return undefined;
  }
  return {
    clusterJewelAffixes: affixes,
    clusterJewelCatalog: catalog,
    handleCraftClusterJewel,
  };
}

interface ItemsTabState {
  readonly activeGame: Game;
  readonly affixOpen: boolean;
  readonly allItems: BuildView["all_items"];
  readonly anointRankSettings: ReturnType<typeof useAnointRankSettings>;
  readonly character: CharacterLimits;
  readonly characterRunes: BuildView["character_runes"];
  readonly clusterCrafter: ReturnType<typeof clusterCrafterProps>;
  readonly craftOpen: boolean;
  readonly equipmentSlots: readonly string[];
  readonly items: BuildView["items"];
  readonly runes: readonly RuneOption[];
  readonly selected: BuildView["items"][number] | undefined;
  readonly selectedBuildItem: BuildView["all_items"][number] | undefined;
  readonly selectedSlot: string;
  readonly setNames: SetNames;
  readonly handleAffixOpenChange: (open: boolean) => void;
  readonly handleCraftOpenChange: (open: boolean) => void;
  readonly handleSelectSlot: (slot: string) => void;
  readonly handleAddSharedItem: (id: number) => void;
  readonly shared: SharedItems;
}

/** The level and attributes of the character, which limit the items that it can use. */
function useCharacterLimits(build: BuildView | undefined): CharacterLimits {
  const level = build?.level ?? 0;
  const strength = build?.stats["Str"] ?? 0;
  const dexterity = build?.stats["Dex"] ?? 0;
  const intelligence = build?.stats["Int"] ?? 0;
  return useMemo(
    () => ({ dexterity, intelligence, level, strength }),
    [dexterity, intelligence, level, strength],
  );
}

function useItemsTabState(props: ItemsTabProps): ItemsTabState {
  const activeGame = props.build?.game ?? props.game;
  const [slot, setSlot] = useState("");
  const [craftOpen, setCraftOpen] = useState(false);
  const [affixOpen, setAffixOpen] = useState(false);
  const anointRankSettings = useAnointRankSettings();
  const shared = useSharedItems(props.sharedItems, props.build?.game);
  const selection = selectedSlotState(props.build, slot, activeGame);
  const clusterCrafter = clusterCrafterProps(
    props.clusterJewelCatalog,
    props.clusterJewelAffixes,
    props.edits.handleCraftClusterJewel,
  );
  const runes = useGameList(props.listRunes, activeGame, {
    enabled: props.build !== undefined && activeGame === "poe2",
    loaded: props.loaded,
  });
  return {
    ...selection,
    activeGame,
    affixOpen,
    anointRankSettings,
    character: useCharacterLimits(props.build),
    clusterCrafter,
    craftOpen,
    handleAddSharedItem: (id) => {
      void props.edits.handleAddSharedItem(id);
    },
    handleAffixOpenChange: setAffixOpen,
    handleCraftOpenChange: setCraftOpen,
    handleSelectSlot: setSlot,
    runes: runes.items,
    setNames: props.build ?? NO_SETS,
    shared,
  };
}

export { useItemsTabState };
export type { ItemsTabProps };
