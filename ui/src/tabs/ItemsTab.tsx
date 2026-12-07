// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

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
  RankUniquesInput,
  RuneOption,
  TreeGraphView,
  UniqueItemOption,
  UniqueRankingResult,
} from "../backend/types";
import type { BuildEdits } from "../state/use-build-edits";
import { EquipCustomItemForm } from "./items/EquipCustomItemForm";
import { EquippedItemNavigator } from "./items/doll/EquippedItemNavigator";
import { ItemEditor } from "./items/ItemEditor";
import { ItemPool } from "./items/pool/ItemPool";
import { ItemSetControls } from "./sets/ItemSetControls";
import type { JSX } from "react";
import { useAnointRankSettings } from "./items/editor-tools/crafting/anoint/anoint-rank-settings";
import { useGameList } from "./use-game-list";
import { useState } from "react";

interface ItemsTabProps {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly tree?: TreeGraphView | undefined;
  readonly edits: BuildEdits;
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
  readonly rankUniquesForSlot?:
    | ((input: RankUniquesInput) => Promise<UniqueRankingResult>)
    | undefined;
}

function selectedSlotState(
  build: BuildView | undefined,
  slot: string,
): {
  readonly allItems: BuildView["all_items"];
  readonly items: BuildView["items"];
  readonly selected: BuildView["items"][number] | undefined;
  readonly selectedBuildItem: BuildView["all_items"][number] | undefined;
} {
  const items = build?.items ?? [];
  const allItems = build?.all_items ?? [];
  const selected = items.find((item) => item.slot === slot) ?? items[0];
  const selectedBuildItem = allItems.find((entry) => entry.id === selected?.id);
  return { allItems, items, selected, selectedBuildItem };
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
  readonly clusterCrafter: ReturnType<typeof clusterCrafterProps>;
  readonly craftOpen: boolean;
  readonly items: BuildView["items"];
  readonly runes: readonly RuneOption[];
  readonly selected: BuildView["items"][number] | undefined;
  readonly selectedBuildItem: BuildView["all_items"][number] | undefined;
  readonly handleAffixOpenChange: (open: boolean) => void;
  readonly handleCraftOpenChange: (open: boolean) => void;
  readonly handleSelectSlot: (slot: string) => void;
}

function useItemsTabState(props: ItemsTabProps): ItemsTabState {
  const activeGame = props.build?.game ?? props.game;
  const [slot, setSlot] = useState("");
  const [craftOpen, setCraftOpen] = useState(false);
  const [affixOpen, setAffixOpen] = useState(false);
  const anointRankSettings = useAnointRankSettings();
  const selection = selectedSlotState(props.build, slot);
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
    clusterCrafter,
    craftOpen,
    handleAffixOpenChange: setAffixOpen,
    handleCraftOpenChange: setCraftOpen,
    handleSelectSlot: setSlot,
    runes: runes.items,
  };
}

/** Equipped items of the active item set, unequipped item/jewel pool, and stat-diff previews. */
function ItemsTab(props: ItemsTabProps): JSX.Element {
  const { build, buildRevision, edits, listBaseItems, listUniques, loaded, rankUniquesForSlot } =
    props;
  const view = useItemsTabState(props);
  return (
    <section aria-label="Items" className="tab-panel">
      <ItemSetControls build={build} edits={edits} />
      <EquipCustomItemForm
        buildRevision={buildRevision}
        game={view.activeGame}
        items={view.items}
        useSecondWeaponSet={build?.use_second_weapon_set ?? false}
        loaded={loaded}
        listBaseItems={listBaseItems}
        listUniques={listUniques}
        canEdit={build !== undefined}
        onEquip={edits.handleEquipCustomItem}
        onAddToPool={edits.handleAddItem}
        onEquipped={view.handleSelectSlot}
        onPreviewEquip={edits.handlePreviewEquipItem}
        onRankUniques={rankUniquesForSlot}
      />
      {view.items.length === 0 && <p className="muted">No items equipped.</p>}
      <div className="items-panel">
        <EquippedItemNavigator
          game={view.activeGame}
          items={view.items}
          selected={view.selected}
          useSecondWeaponSet={build?.use_second_weapon_set ?? false}
          onSelect={view.handleSelectSlot}
          onToggleFlask={edits.handleToggleFlask}
          onUnequip={edits.handleUnequipSlot}
        />
        {view.selected !== undefined && (
          <ItemEditor
            key={`${view.selected.slot}:${view.selected.id}`}
            buildRevision={buildRevision}
            game={view.activeGame}
            loaded={loaded}
            item={view.selected}
            controls={view.selectedBuildItem?.controls}
            tree={props.tree}
            listBaseItems={listBaseItems}
            availableItemAffixes={props.availableItemAffixes}
            rankAnoints={props.rankAnoints}
            anointRankSettings={view.anointRankSettings}
            runesCatalog={view.runes}
            controlHandlers={edits}
            craftOpen={view.craftOpen}
            onCraftOpenChange={view.handleCraftOpenChange}
            affixOpen={view.affixOpen}
            onAffixOpenChange={view.handleAffixOpenChange}
            onSave={edits.handleUpdateItemText}
            onPreview={edits.handlePreviewUpdateItemText}
          />
        )}
      </div>
      <ItemPool
        buildRevision={buildRevision}
        game={view.activeGame}
        loaded={loaded}
        allItems={view.allItems}
        jewelSockets={build?.jewel_sockets ?? []}
        useSecondWeaponSet={build?.use_second_weapon_set ?? false}
        tree={props.tree}
        listBaseItems={listBaseItems}
        availableItemAffixes={props.availableItemAffixes}
        rankAnoints={props.rankAnoints}
        anointRankSettings={view.anointRankSettings}
        runesCatalog={view.runes}
        controlHandlers={edits}
        canEdit={build !== undefined}
        clusterCrafter={view.clusterCrafter}
        onAddItem={edits.handleAddItem}
        onUpdateItemById={edits.handleUpdateItemById}
        onDeleteItem={edits.handleDeleteItem}
        onDeleteItems={edits.handleDeleteItems}
        onEquipPoolItem={edits.handleEquipPoolItem}
        onDuplicatePoolItem={edits.handleDuplicatePoolItem}
        onPreviewEquip={edits.handlePreviewEquipItem}
      />
    </section>
  );
}

export { ItemsTab };
