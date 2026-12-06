// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  AnointRankResult,
  BaseItemOption,
  BuildView,
  Game,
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

/** Equipped items of the active item set, unequipped item/jewel pool, and stat-diff previews. */
function ItemsTab({
  build,
  buildRevision,
  game,
  loaded,
  tree,
  edits,
  listBaseItems,
  listRunes,
  listUniques,
  rankAnoints,
  rankUniquesForSlot,
}: ItemsTabProps): JSX.Element {
  const activeGame = build?.game ?? game;
  const [slot, setSlot] = useState("");
  const [craftOpen, setCraftOpen] = useState(false);
  const anointRankSettings = useAnointRankSettings();
  const { allItems, items, selected, selectedBuildItem } = selectedSlotState(build, slot);
  const runes = useGameList(listRunes, activeGame, {
    enabled: build !== undefined && activeGame === "poe2",
    loaded,
  });
  return (
    <section aria-label="Items" className="tab-panel">
      <ItemSetControls build={build} edits={edits} />
      <EquipCustomItemForm
        buildRevision={buildRevision}
        game={activeGame}
        loaded={loaded}
        listBaseItems={listBaseItems}
        listUniques={listUniques}
        canEdit={build !== undefined}
        onEquip={edits.handleEquipCustomItem}
        onAddToPool={edits.handleAddItem}
        onEquipped={setSlot}
        onPreviewEquip={edits.handlePreviewEquipItem}
        onRankUniques={rankUniquesForSlot}
      />
      {items.length === 0 && <p className="muted">No items equipped.</p>}
      <div className="items-panel">
        <EquippedItemNavigator
          game={activeGame}
          items={items}
          selected={selected}
          useSecondWeaponSet={build?.use_second_weapon_set ?? false}
          onSelect={setSlot}
          onToggleFlask={edits.handleToggleFlask}
          onUnequip={edits.handleUnequipSlot}
        />
        {selected !== undefined && (
          <ItemEditor
            key={`${selected.slot}:${selected.raw}`}
            buildRevision={buildRevision}
            game={activeGame}
            loaded={loaded}
            item={selected}
            controls={selectedBuildItem?.controls}
            tree={tree}
            listBaseItems={listBaseItems}
            rankAnoints={rankAnoints}
            anointRankSettings={anointRankSettings}
            runesCatalog={runes.items}
            controlHandlers={edits}
            craftOpen={craftOpen}
            onCraftOpenChange={setCraftOpen}
            onSave={edits.handleUpdateItemText}
            onPreview={edits.handlePreviewUpdateItemText}
          />
        )}
      </div>
      <ItemPool
        buildRevision={buildRevision}
        game={activeGame}
        loaded={loaded}
        allItems={allItems}
        jewelSockets={build?.jewel_sockets ?? []}
        tree={tree}
        listBaseItems={listBaseItems}
        rankAnoints={rankAnoints}
        anointRankSettings={anointRankSettings}
        runesCatalog={runes.items}
        controlHandlers={edits}
        canEdit={build !== undefined}
        onAddItem={edits.handleAddItem}
        onUpdateItemById={edits.handleUpdateItemById}
        onDeleteItem={edits.handleDeleteItem}
        onEquipPoolItem={edits.handleEquipPoolItem}
        onDuplicatePoolItem={edits.handleDuplicatePoolItem}
        onPreviewEquip={edits.handlePreviewEquipItem}
      />
    </section>
  );
}

export { ItemsTab };
